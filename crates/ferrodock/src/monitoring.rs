use std::sync::Arc;
use std::time::Duration;

use ferrodock_core::AppResult;
use ferrodock_core::config::AppConfig;
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::monitoring::{MonitoringParts, MonitoringService, Trackers};
use ferrodock_engine::deploy::DeployContext;
use time::OffsetDateTime;
use tokio::time::MissedTickBehavior;
use tokio_util::sync::CancellationToken;

const SAMPLE_INTERVAL: Duration = Duration::from_mins(1);
const TICKS_BETWEEN_SWEEPS: u32 = 60;

pub fn service(
    config: &AppConfig,
    store: &PgStore,
    deploy: &DeployContext,
    audit: AuditLog,
) -> MonitoringService {
    MonitoringService::new(MonitoringParts {
        repo: Arc::new(store.clone()),
        servers: Arc::new(store.clone()),
        fleet: deploy.fleet.clone(),
        audit,
        events: deploy.events.clone(),
        data_dir: config.data_dir.clone(),
    })
}

async fn observe(
    service: &MonitoringService,
    trackers: &mut Trackers,
    with_sweep: bool,
) -> AppResult<()> {
    let now = OffsetDateTime::now_utc();
    if with_sweep {
        service.forget_old(now).await?;
    }
    service.sample(trackers, now).await
}

pub fn schedule(service: MonitoringService, shutdown: CancellationToken) {
    tokio::spawn(async move {
        let mut trackers = Trackers::new();
        let mut ticker = tokio::time::interval(SAMPLE_INTERVAL);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
        for tick in (0..TICKS_BETWEEN_SWEEPS).cycle() {
            tokio::select! {
                () = shutdown.cancelled() => return,
                _ = ticker.tick() => {}
            }
            if let Err(error) = observe(&service, &mut trackers, tick == 0).await {
                tracing::warn!(code = error.code(), "servers not measured");
            }
        }
    });
}
