use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ferrodock_core::config::AppConfig;
use ferrodock_core::events::EventBus;
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::databases::{DatabaseService, DatabaseServiceParts};
use ferrodock_domain::scheduled_backups::{ScheduledBackupParts, ScheduledBackupService};
use ferrodock_engine::databases::DatabaseContext;
use ferrodock_engine::deploy::DeployContext;
use ferrodock_engine::scheduled_backups::BackupJobContext;
use ferrodock_infra::deploy_log::DeployLogs;
use ferrodock_infra::partial_uploads::remove_abandoned_uploads;

use time::OffsetDateTime;
use tokio_util::sync::CancellationToken;

use crate::delivery::panel_host;

const SCHEDULE_TICK: Duration = Duration::from_secs(60);
const WATCH_EVERY_TICKS: u32 = 60;
const FIRST_WATCH_TICK: u32 = 10;

pub fn context(config: &AppConfig, store: &PgStore, deploy: &DeployContext) -> DatabaseContext {
    DatabaseContext {
        fleet: deploy.fleet.clone(),
        repo: Arc::new(store.clone()),
        secrets: deploy.secrets.clone(),
        logs: DeployLogs::new(config.data_dir.join("database-logs")),
    }
}

pub fn service(
    config: &AppConfig,
    store: &PgStore,
    databases: &DatabaseContext,
    audit: AuditLog,
) -> DatabaseService {
    let public_host = config
        .public_ip
        .map(|ip| ip.to_string())
        .or_else(|| panel_host(config));
    DatabaseService::new(DatabaseServiceParts {
        repo: databases.repo.clone(),
        jobs: Arc::new(store.clone()),
        fleet: databases.fleet.clone(),
        secrets: databases.secrets.clone(),
        logs: databases.logs.clone(),
        audit,
        public_host,
    })
}

pub fn backup_root(config: &AppConfig) -> PathBuf {
    config.data_dir.join("database-backups")
}

pub fn backup_jobs(
    config: &AppConfig,
    store: &PgStore,
    databases: &DatabaseContext,
    events: Arc<dyn EventBus>,
) -> BackupJobContext {
    let shared = Arc::new(store.clone());
    BackupJobContext {
        fleet: databases.fleet.clone(),
        databases: shared.clone(),
        applications: shared.clone(),
        destinations: shared.clone(),
        policies: shared.clone(),
        runs: shared,
        secrets: databases.secrets.clone(),
        events,
        local_root: backup_root(config),
        time_limit: Duration::from_hours(u64::from(config.backup_time_limit_hours.max(1))),
    }
}

pub fn backup_service(
    config: &AppConfig,
    store: &PgStore,
    databases: &DatabaseContext,
    (audit, events): (AuditLog, Arc<dyn EventBus>),
) -> ScheduledBackupService {
    let shared = Arc::new(store.clone());
    ScheduledBackupService::new(ScheduledBackupParts {
        databases: shared.clone(),
        applications: shared.clone(),
        runtime_configs: shared.clone(),
        destinations: shared.clone(),
        policies: shared.clone(),
        runs: shared.clone(),
        jobs: shared,
        secrets: databases.secrets.clone(),
        audit,
        events,
        local_root: backup_root(config),
    })
}

async fn remove_unfinished(local_root: PathBuf) {
    let removed = remove_abandoned_uploads(local_root).await;
    if removed > 0 {
        tracing::info!(removed, "removed unfinished backup files");
    }
}

async fn watch(service: &ScheduledBackupService) {
    if let Err(error) = service.watch(OffsetDateTime::now_utc()).await {
        tracing::warn!(code = error.code(), "overdue backup check failed");
    }
}

pub fn schedule_backups(
    service: ScheduledBackupService,
    local_root: PathBuf,
    shutdown: CancellationToken,
) {
    tokio::spawn(async move {
        for tick in (0..WATCH_EVERY_TICKS).cycle() {
            if tick == FIRST_WATCH_TICK {
                remove_unfinished(local_root.clone()).await;
                watch(&service).await;
            }
            match service.run_due(OffsetDateTime::now_utc()).await {
                Ok(0) => {}
                Ok(queued) => tracing::info!(queued, "scheduled database backups queued"),
                Err(error) => tracing::warn!(code = error.code(), "backup schedule check failed"),
            }
            tokio::select! {
                () = shutdown.cancelled() => return,
                () = tokio::time::sleep(SCHEDULE_TICK) => {}
            }
        }
    });
}
