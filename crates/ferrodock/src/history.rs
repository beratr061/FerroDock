use std::time::Duration;

use ferrodock_core::AppResult;
use ferrodock_core::config::AppConfig;
use ferrodock_db::pg::PgStore;
use ferrodock_db::{HistoryRepo, WorkloadOwnerRepo};
use ferrodock_infra::deploy_log::DeployLogs;
use time::OffsetDateTime;
use tokio_util::sync::CancellationToken;

use crate::{scheduled_tasks, wiring};

const INTERVAL: Duration = Duration::from_hours(24);
const FIRST_SWEEP: Duration = Duration::from_mins(10);
const MIN_LOG_AGE: Duration = Duration::from_hours(1);

struct Sweeper {
    store: PgStore,
    logs: Vec<DeployLogs>,
    history_days: u32,
    audit_days: u32,
}

fn days_ago(days: u32) -> Option<OffsetDateTime> {
    (days > 0).then(|| OffsetDateTime::now_utc() - time::Duration::days(i64::from(days)))
}

impl Sweeper {
    async fn trim_records(&self) -> AppResult<()> {
        let mut removed = 0;
        if let Some(before) = days_ago(self.history_days) {
            removed += self.store.trim_deployments(before).await?;
            removed += self.store.trim_jobs(before).await?;
            removed += self.store.trim_backup_runs(before).await?;
        }
        if let Some(before) = days_ago(self.audit_days) {
            removed += self.store.trim_audit(before).await?;
        }
        if removed > 0 {
            tracing::info!(removed, "old history records removed");
        }
        Ok(())
    }

    async fn remove_orphan_logs(&self) -> AppResult<()> {
        for logs in &self.logs {
            let candidates = logs.untouched_for(MIN_LOG_AGE).await?;
            for id in self.store.runs_without_owner(&candidates).await? {
                logs.remove(id).await;
            }
        }
        Ok(())
    }
}

pub fn schedule(config: &AppConfig, store: &PgStore, shutdown: CancellationToken) {
    let sweeper = Sweeper {
        store: store.clone(),
        logs: vec![
            wiring::deployment_logs(config),
            scheduled_tasks::logs(config),
        ],
        history_days: config.history_days,
        audit_days: config.audit_days,
    };
    tokio::spawn(async move {
        let mut wait = FIRST_SWEEP;
        loop {
            tokio::select! {
                () = shutdown.cancelled() => return,
                () = tokio::time::sleep(wait) => {}
            }
            wait = INTERVAL;
            if let Err(error) = sweeper.trim_records().await {
                tracing::warn!(code = error.code(), "old history records not removed");
            }
            if let Err(error) = sweeper.remove_orphan_logs().await {
                tracing::warn!(code = error.code(), "log sweep failed");
            }
        }
    });
}
