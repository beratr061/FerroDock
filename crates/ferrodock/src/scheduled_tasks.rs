use std::sync::Arc;
use std::time::Duration;

use ferrodock_core::config::AppConfig;
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::scheduled_tasks::{ScheduledTaskParts, ScheduledTaskService};
use ferrodock_domain::servers::Fleet;
use ferrodock_engine::deploy::DeployContext;
use ferrodock_engine::scheduled_tasks::TaskContext;
use ferrodock_infra::deploy_log::DeployLogs;
use time::OffsetDateTime;
use tokio_util::sync::CancellationToken;

const SCHEDULE_TICK: Duration = Duration::from_secs(20);

pub fn logs(config: &AppConfig) -> DeployLogs {
    DeployLogs::new(config.data_dir.join("task-logs"))
}

pub fn service(
    config: &AppConfig,
    store: &PgStore,
    fleet: Fleet,
    audit: AuditLog,
) -> ScheduledTaskService {
    let shared = Arc::new(store.clone());
    ScheduledTaskService::new(ScheduledTaskParts {
        tasks: shared.clone(),
        runs: shared.clone(),
        applications: shared.clone(),
        fleet,
        jobs: shared,
        logs: logs(config),
        audit,
    })
}

pub fn context(config: &AppConfig, store: &PgStore, deploy: &DeployContext) -> TaskContext {
    let shared = Arc::new(store.clone());
    TaskContext {
        fleet: deploy.fleet.clone(),
        tasks: shared.clone(),
        runs: shared.clone(),
        applications: shared,
        logs: logs(config),
        events: deploy.events.clone(),
    }
}

pub fn schedule(service: ScheduledTaskService, shutdown: CancellationToken) {
    tokio::spawn(async move {
        while !shutdown.is_cancelled() {
            if let Err(error) = service.run_due(OffsetDateTime::now_utc()).await {
                tracing::warn!(code = error.code(), "task schedule check failed");
            }
            tokio::select! {
                () = shutdown.cancelled() => return,
                () = tokio::time::sleep(SCHEDULE_TICK) => {}
            }
        }
    });
}
