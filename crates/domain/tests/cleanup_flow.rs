#[path = "common/applications.rs"]
mod applications;
mod common;

use std::sync::{Arc, Mutex, PoisonError};

use ferrodock_core::events::{DomainEvent, EventBus};
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::deployments::{DeploymentArtifact, DeploymentKind, NewDeployment};
use ferrodock_db::jobs::{JobOutcome, LOCAL_QUEUE, MAINTENANCE_QUEUE, NewJob};
use ferrodock_db::pg::PgStore;
use ferrodock_db::{CleanupRepo, DeploymentRepo, JobQueue};
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::auth::{Principal, Role};
use ferrodock_domain::cleanup::{
    CleanupInput, CleanupParts, CleanupScope, CleanupService, CleanupTrigger,
};
use ferrodock_infra::disk::DiskUsage;
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

#[derive(Default)]
struct Counter(Mutex<usize>);

impl EventBus for Counter {
    fn publish(&self, _event: DomainEvent) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) += 1;
    }
}

fn service(store: &Arc<PgStore>, events: &Arc<Counter>) -> CleanupService {
    CleanupService::new(CleanupParts {
        repo: store.clone(),
        audit: AuditLog::new(store.clone()),
        events: events.clone(),
        data_dir: std::env::temp_dir(),
    })
}

fn input() -> CleanupInput {
    CleanupInput {
        enabled: true,
        schedule: "0 4 * * *".to_owned(),
        timezone: "UTC".to_owned(),
        scopes: vec![CleanupScope::BuildCache, CleanupScope::Images],
        disk_percent: 80,
        clean_when_full: true,
    }
}

fn code<T>(result: AppResult<T>) -> Option<&'static str> {
    result.err().map(|error: AppError| error.code())
}

async fn finish_cleanup(store: &PgStore) -> AppResult<()> {
    if let Some(job) = store.claim(MAINTENANCE_QUEUE, "w", 1).await? {
        store.complete(job.id, JobOutcome::Succeeded).await?;
    }
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn cleanups_run_on_schedule_by_hand_and_when_the_disk_fills(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let events = Arc::new(Counter::default());
    let cleanup = service(&store, &events);
    let now = OffsetDateTime::now_utc();
    assert!(!cleanup.run_due(now).await?);

    let admin = Principal {
        role: Role::Admin,
        ..owner.clone()
    };
    assert_eq!(code(cleanup.overview(&admin).await), Some("FORBIDDEN"));
    let nothing = CleanupInput {
        scopes: Vec::new(),
        ..input()
    };
    assert_eq!(
        code(cleanup.configure(actor, nothing).await),
        Some("CLEANUP_SCOPE_REQUIRED")
    );
    cleanup.configure(actor, input()).await?;
    assert!(!cleanup.run_due(now).await?);
    assert!(cleanup.run_due(now + Duration::days(2)).await?);
    assert_eq!(
        code(cleanup.run_now(actor, &[CleanupScope::Images]).await),
        Some("CLEANUP_STILL_RUNNING")
    );
    finish_cleanup(&store).await?;

    let usage = |used_percent| DiskUsage {
        total_bytes: 100,
        used_bytes: 90,
        available_bytes: 10,
        used_percent,
    };
    cleanup.react(usage(79), now).await?;
    assert_eq!(store.cleanups().await?.len(), 1);
    cleanup.react(usage(90), now).await?;
    finish_cleanup(&store).await?;
    cleanup.react(usage(90), now).await?;
    let runs = store.cleanups().await?;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].trigger, CleanupTrigger::Disk);
    assert_eq!(
        runs[0].scopes,
        [CleanupScope::Images, CleanupScope::BuildCache]
    );
    let published = *events.0.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(published, 2);
    Ok(())
}

async fn released(store: &PgStore, application_id: Id, image: &str) -> AppResult<()> {
    let id = Id::new();
    let deployment = NewDeployment {
        id,
        application_id,
        kind: DeploymentKind::Deploy,
        rollback_of: None,
        created_by: None,
        commit_sha: None,
        git_tag: None,
        job: NewJob {
            organization_id: None,
            kind: "test".to_owned(),
            queue: LOCAL_QUEUE.to_owned(),
            group_key: None,
            payload: serde_json::json!({}),
        },
    };
    let record = store.create(deployment).await?;
    let artifact = DeploymentArtifact {
        commit_sha: None,
        image_ref: format!("fd/app:{image}"),
        image_id: format!("sha256:{image}"),
    };
    store.record_artifact(id, artifact).await?;
    store.claim(LOCAL_QUEUE, "w", 1).await?;
    store.complete(record.job_id, JobOutcome::Succeeded).await
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn images_needed_for_rollback_are_protected(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let application = applications::application_in(&store, actor, "Shop").await?;
    for image in ["a", "b", "c"] {
        released(&store, application, image).await?;
    }
    assert_eq!(store.kept_images().await?.len(), 6);
    let mut settings = store.settings(application).await?;
    settings.kept_images = 2;
    store.replace_settings(application, settings).await?;
    let mut kept = store.kept_images().await?;
    kept.sort();
    assert_eq!(kept, ["fd/app:b", "fd/app:c", "sha256:b", "sha256:c"]);
    Ok(())
}
