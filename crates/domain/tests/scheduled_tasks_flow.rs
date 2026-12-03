#[path = "common/applications.rs"]
mod applications;
mod common;

use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::WorkloadOwnerRepo;
use ferrodock_db::jobs::{JobOutcome, JobStatus, MAINTENANCE_QUEUE};
use ferrodock_db::pg::PgStore;
use ferrodock_db::{JobQueue, ScheduledTaskRepo};
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::auth::{Principal, Role};
use ferrodock_domain::scheduled_tasks::{
    ScheduledTaskParts, ScheduledTaskService, TaskInput, TaskTarget,
};
use ferrodock_domain::servers::Fleet;
use ferrodock_infra::deploy_log::DeployLogs;
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::proxy::ProxyRoutes;
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

fn service(store: &Arc<PgStore>) -> AppResult<ScheduledTaskService> {
    Ok(ScheduledTaskService::new(ScheduledTaskParts {
        tasks: store.clone(),
        runs: store.clone(),
        applications: store.clone(),
        jobs: store.clone(),
        logs: DeployLogs::new(std::env::temp_dir().join(format!("fd-tasks-{}", Id::new()))),
        audit: AuditLog::new(store.clone()),
        fleet: Fleet::local(DockerEngine::connect_local()?, ProxyRoutes::new(None)),
    }))
}

fn input() -> TaskInput {
    TaskInput {
        name: "Clear cache".to_owned(),
        command: " php artisan cache:clear ".to_owned(),
        service: Some("web".to_owned()),
        schedule: "*/5 * * * *".to_owned(),
        timezone: "europe/istanbul".to_owned(),
        timeout_seconds: 60,
        enabled: true,
    }
}

fn code<T>(result: AppResult<T>) -> Option<&'static str> {
    result.err().map(|error: AppError| error.code())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn tasks_are_validated_and_stay_in_their_organization(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let application =
        TaskTarget::Application(applications::application_in(&store, actor, "Shop").await?);
    let tasks = service(&store)?;
    let task = tasks.create(actor, application, input()).await?;
    assert_eq!(task.command, "php artisan cache:clear");
    assert_eq!(task.timezone, "Europe/Istanbul");
    assert_eq!(task.service, None);
    assert_eq!(
        code(tasks.create(actor, application, input()).await),
        Some("TASK_EXISTS")
    );
    let unscheduled = TaskInput {
        schedule: "soon".to_owned(),
        ..input()
    };
    assert_eq!(
        code(tasks.update(actor, task.id, unscheduled).await),
        Some("SCHEDULE_INVALID")
    );

    let stranger = Principal {
        organization_id: Id::new(),
        ..owner.clone()
    };
    assert_eq!(
        code(tasks.runs(&stranger, task.id).await),
        Some("TASK_NOT_FOUND")
    );
    let viewer = Principal {
        role: Role::Viewer,
        ..owner.clone()
    };
    let viewing = Actor {
        principal: &viewer,
        ip_address: None,
    };
    assert_eq!(
        code(tasks.run_now(viewing, task.id).await),
        Some("FORBIDDEN")
    );
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn a_due_task_is_skipped_while_the_previous_run_is_active(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let application =
        TaskTarget::Application(applications::application_in(&store, actor, "Shop").await?);
    let tasks = service(&store)?;
    let task = tasks.create(actor, application, input()).await?;
    let manual = tasks.run_now(actor, task.id).await?;
    assert_eq!(
        code(tasks.run_now(actor, task.id).await),
        Some("TASK_STILL_RUNNING")
    );

    let now = OffsetDateTime::now_utc();
    let mut due = task.clone();
    due.next_run_at = now - Duration::minutes(1);
    store.save_task(due.clone()).await?;
    assert_eq!(tasks.run_due(now).await?, 0);
    let skipped = &tasks.runs(&owner, task.id).await?[0];
    let forgotten = Id::new();
    let orphans = store.runs_without_owner(&[skipped.id, forgotten]).await?;
    assert_eq!(orphans, vec![forgotten]);
    assert_eq!(skipped.status, JobStatus::Cancelled);
    assert_eq!(skipped.error_code.as_deref(), Some("TASK_STILL_RUNNING"));

    let claimed = store.claim(MAINTENANCE_QUEUE, "w", 1).await?;
    assert_eq!(claimed.map(|job| job.id), Some(manual.job_id));
    store.complete(manual.job_id, JobOutcome::Succeeded).await?;
    store.save_task(due).await?;
    assert_eq!(tasks.run_due(now).await?, 1);
    assert_eq!(tasks.run_due(now).await?, 0);

    let listed = tasks.list(&owner, application).await?;
    let latest = listed[0].1.clone().map(|run| (run.manual, run.status));
    assert_eq!(latest, Some((false, JobStatus::Queued)));
    tasks.delete(actor, task.id).await?;
    assert!(store.claim(MAINTENANCE_QUEUE, "w", 1).await?.is_none());
    Ok(())
}
