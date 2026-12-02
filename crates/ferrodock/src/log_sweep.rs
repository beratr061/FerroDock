use std::sync::Arc;
use std::time::Duration;

use ferrodock_core::AppResult;
use ferrodock_db::WorkloadOwnerRepo;
use ferrodock_infra::deploy_log::DeployLogs;
use tokio_util::sync::CancellationToken;

const INTERVAL: Duration = Duration::from_hours(24);
const FIRST_SWEEP: Duration = Duration::from_mins(10);
const MIN_AGE: Duration = Duration::from_hours(1);

async fn sweep(logs: &DeployLogs, owners: &dyn WorkloadOwnerRepo) -> AppResult<()> {
    let candidates = logs.untouched_for(MIN_AGE).await?;
    for id in owners.runs_without_owner(&candidates).await? {
        logs.remove(id).await;
    }
    Ok(())
}

pub fn schedule(
    directories: Vec<DeployLogs>,
    owners: Arc<dyn WorkloadOwnerRepo>,
    shutdown: CancellationToken,
) {
    tokio::spawn(async move {
        let mut wait = FIRST_SWEEP;
        loop {
            tokio::select! {
                () = shutdown.cancelled() => return,
                () = tokio::time::sleep(wait) => {}
            }
            wait = INTERVAL;
            for logs in &directories {
                if let Err(error) = sweep(logs, owners.as_ref()).await {
                    tracing::warn!(code = error.code(), "log sweep failed");
                }
            }
        }
    });
}
