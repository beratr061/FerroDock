use std::sync::Arc;
use std::time::Duration;

use ferrodock_core::AppResult;
use ferrodock_core::config::AppConfig;
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::cleanup::{CleanupParts, CleanupService};
use ferrodock_engine::cleanup::CleanupContext;
use ferrodock_engine::deploy::DeployContext;
use ferrodock_engine::updater::UpdateLauncher;
use time::OffsetDateTime;
use tokio_util::sync::CancellationToken;

const TICK: Duration = Duration::from_mins(1);
const DISK_CHECK_TICKS: u32 = 10;

pub fn service(
    config: &AppConfig,
    store: &PgStore,
    deploy: &DeployContext,
    audit: AuditLog,
) -> CleanupService {
    CleanupService::new(CleanupParts {
        repo: Arc::new(store.clone()),
        audit,
        events: deploy.events.clone(),
        data_dir: config.data_dir.clone(),
    })
}

pub fn context(store: &PgStore, deploy: &DeployContext, updates: UpdateLauncher) -> CleanupContext {
    CleanupContext {
        docker: deploy.docker.clone(),
        repo: Arc::new(store.clone()),
        updates,
        events: deploy.events.clone(),
        data_dir: deploy.data_dir.clone(),
        activity: ferrodock_engine::jobs::Activity::default(),
    }
}

async fn check(service: &CleanupService, with_disk: bool) -> AppResult<()> {
    let now = OffsetDateTime::now_utc();
    service.run_due(now).await?;
    if with_disk {
        service.watch_disk(now).await?;
    }
    Ok(())
}

pub fn schedule(service: CleanupService, shutdown: CancellationToken) {
    tokio::spawn(async move {
        for tick in (0..DISK_CHECK_TICKS).cycle() {
            if let Err(error) = check(&service, tick == 0).await {
                tracing::warn!(code = error.code(), "cleanup check failed");
            }
            tokio::select! {
                () = shutdown.cancelled() => return,
                () = tokio::time::sleep(TICK) => {}
            }
        }
    });
}
