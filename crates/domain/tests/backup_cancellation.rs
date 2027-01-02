#[path = "common/backups.rs"]
mod backups;
mod common;

use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::backups::RunOutcome;
use ferrodock_db::jobs::{JobOutcome, JobRecord, LOCAL_QUEUE};
use ferrodock_db::pg::PgStore;
use ferrodock_db::{BackupRunRepo, JobQueue};
use ferrodock_domain::audit::Actor;
use ferrodock_domain::auth::{Principal, Role};
use ferrodock_domain::scheduled_backups::{BackupTarget, NewDestinationInput};
use sqlx::PgPool;

use backups::{backups, database};

async fn next_job(store: &PgStore) -> AppResult<JobRecord> {
    store
        .claim(LOCAL_QUEUE, "w", 1)
        .await?
        .ok_or_else(|| AppError::validation("NO_JOB_QUEUED"))
}

fn code<T>(result: AppResult<T>) -> Option<&'static str> {
    result.err().map(|error| error.code())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn backups_can_be_cancelled_but_restores_cannot(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let target = BackupTarget::Database(database(&store, actor).await?);
    let deploy = next_job(&store).await?;
    store.complete(deploy.id, JobOutcome::Succeeded).await?;
    let service = backups(&store)?;
    let local = NewDestinationInput {
        name: "Local disk".to_owned(),
        path_prefix: None,
        s3: None,
    };
    let destination = service.create_destination(actor, local).await?.id;

    let queued = service
        .back_up_now(actor, target.clone(), destination)
        .await?;
    service.cancel_backup(actor, queued.id).await?;
    let runs = service.runs(&owner, &target).await?;
    assert_eq!(runs[0].status, "cancelled");
    let again = service.cancel_backup(actor, queued.id).await;
    assert_eq!(code(again), Some("BACKUP_NOT_CANCELLABLE"));

    let running = service
        .back_up_now(actor, target.clone(), destination)
        .await?;
    let job = next_job(&store).await?;
    let stranger = Principal {
        organization_id: Id::new(),
        ..owner.clone()
    };
    let viewer = Principal {
        role: Role::Viewer,
        ..owner.clone()
    };
    for (principal, refusal) in [(&stranger, "BACKUP_NOT_FOUND"), (&viewer, "FORBIDDEN")] {
        let outsider = Actor {
            principal,
            ip_address: None,
        };
        let refused = service.cancel_backup(outsider, running.id).await;
        assert_eq!(code(refused), Some(refusal));
    }
    service.cancel_backup(actor, running.id).await?;
    assert!(store.cancel_requested(job.id).await?);
    store.complete(job.id, JobOutcome::Cancelled).await?;

    let stored = service.back_up_now(actor, target, destination).await?;
    let job = next_job(&store).await?;
    let outcome = RunOutcome {
        status: "succeeded",
        object_key: Some("dump.fdenc".to_owned()),
        size_bytes: Some(1),
        error_code: None,
    };
    store.finish_run(stored.id, outcome).await?;
    store.complete(job.id, JobOutcome::Succeeded).await?;
    let restore = service.restore(actor, stored.id).await?;
    let refused = service.cancel_backup(actor, restore.id).await;
    assert_eq!(code(refused), Some("BACKUP_NOT_CANCELLABLE"));
    Ok(())
}
