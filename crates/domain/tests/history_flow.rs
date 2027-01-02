#[path = "common/applications.rs"]
mod applications;
mod common;

use std::sync::Arc;

use ferrodock_core::{AppResult, Id};
use ferrodock_db::deployments::{
    DeploymentArtifact, DeploymentKind, LISTED_DEPLOYMENTS, NewDeployment,
};
use ferrodock_db::jobs::{JobOutcome, LOCAL_QUEUE, NewJob};
use ferrodock_db::pg::PgStore;
use ferrodock_db::{DeploymentRepo, HistoryRepo, JobQueue};
use ferrodock_domain::audit::Actor;
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

fn job() -> NewJob {
    NewJob {
        organization_id: None,
        kind: "test".to_owned(),
        queue: LOCAL_QUEUE.to_owned(),
        group_key: None,
        payload: serde_json::json!({}),
    }
}

async fn finished(store: &PgStore, application_id: Id, outcome: JobOutcome) -> AppResult<Id> {
    let id = Id::new();
    let deployment = NewDeployment {
        id,
        application_id,
        kind: DeploymentKind::Deploy,
        rollback_of: None,
        created_by: None,
        commit_sha: None,
        git_tag: None,
        job: job(),
    };
    let record = store.create(deployment).await?;
    let artifact = DeploymentArtifact {
        commit_sha: None,
        image_ref: format!("fd/app:{id}"),
        image_id: format!("sha256:{id}"),
    };
    store.record_artifact(id, artifact).await?;
    store.claim(LOCAL_QUEUE, "w", 1).await?;
    store.complete(record.job_id, outcome).await?;
    Ok(id)
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn trimming_keeps_the_live_version_and_everything_shown(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let application = applications::application_in(&store, actor, "Shop").await?;
    let mut settings = store.settings(application).await?;
    settings.kept_images = 2;
    store.replace_settings(application, settings).await?;
    let mut released = Vec::new();
    for _ in 0..3 {
        released.push(finished(&store, application, JobOutcome::Succeeded).await?);
    }
    let failure = || JobOutcome::Failed {
        code: "BUILD_FAILED".to_owned(),
    };
    for _ in 0..=LISTED_DEPLOYMENTS {
        finished(&store, application, failure()).await?;
    }

    let now = OffsetDateTime::now_utc();
    assert_eq!(store.trim_deployments(now - Duration::days(1)).await?, 0);
    assert_eq!(store.trim_deployments(now + Duration::days(1)).await?, 2);
    let left = store.successful(application).await?;
    let left: Vec<Id> = left.into_iter().map(|deployment| deployment.id).collect();
    assert_eq!(left, [released[2], released[1]]);
    let shown = store.list(application, LISTED_DEPLOYMENTS).await?;
    assert_eq!(shown.len(), 30);
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn trimming_jobs_spares_waiting_ones_and_deployments(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let application = applications::application_in(&store, actor, "Shop").await?;
    let live = finished(&store, application, JobOutcome::Succeeded).await?;
    let done = store.enqueue(job()).await?;
    store.claim(LOCAL_QUEUE, "w", 1).await?;
    store.complete(done.id, JobOutcome::Succeeded).await?;
    let waiting = store.enqueue(job()).await?;

    let later = OffsetDateTime::now_utc() + Duration::days(1);
    assert_eq!(store.trim_jobs(later).await?, 1);
    assert!(JobQueue::find(store.as_ref(), done.id).await?.is_none());
    assert!(JobQueue::find(store.as_ref(), waiting.id).await?.is_some());
    assert!(DeploymentRepo::find(store.as_ref(), live).await?.is_some());
    assert!(store.trim_audit(later).await? > 0);
    assert_eq!(store.trim_audit(later).await?, 0);
    Ok(())
}
