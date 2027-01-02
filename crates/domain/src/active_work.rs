use std::time::Duration;

use ferrodock_core::{AppError, AppResult};
use ferrodock_db::JobQueue;
use tokio::time::{Instant, sleep};

const STOP_WAIT: Duration = Duration::from_secs(45);
const CHECK_INTERVAL: Duration = Duration::from_millis(250);

pub(crate) async fn stop_active_work(jobs: &dyn JobQueue, group_key: &str) -> AppResult<()> {
    stop_within(jobs, group_key, STOP_WAIT).await
}

async fn stop_within(jobs: &dyn JobQueue, group_key: &str, wait: Duration) -> AppResult<()> {
    let deadline = Instant::now() + wait;
    loop {
        jobs.cancel_group(group_key).await?;
        if !jobs.group_is_running(group_key).await? {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(AppError::conflict("RESOURCE_STILL_STOPPING"));
        }
        sleep(CHECK_INTERVAL).await;
    }
}

#[cfg(test)]
mod tests {
    use ferrodock_db::jobs::{JobOutcome, JobStatus, LOCAL_QUEUE, NewJob};
    use ferrodock_db::pg::PgStore;
    use sqlx::PgPool;

    use super::*;

    fn job() -> NewJob {
        NewJob {
            organization_id: None,
            kind: "deployment".to_owned(),
            queue: LOCAL_QUEUE.to_owned(),
            group_key: Some("app".to_owned()),
            payload: serde_json::json!({}),
        }
    }

    #[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
    async fn waits_until_the_running_job_has_really_stopped(pool: PgPool) -> AppResult<()> {
        let store = PgStore::from_pool(pool);
        let running = store.enqueue(job()).await?;
        store.claim(LOCAL_QUEUE, "w", 1).await?;
        let queued = store.enqueue(job()).await?;
        let busy = stop_within(&store, "app", Duration::from_millis(300)).await;
        assert_eq!(
            busy.err().map(|error| error.code()),
            Some("RESOURCE_STILL_STOPPING")
        );
        assert!(store.cancel_requested(running.id).await?);
        let queued = store.find(queued.id).await?.map(|job| job.status);
        assert_eq!(queued, Some(JobStatus::Cancelled));
        store.complete(running.id, JobOutcome::Cancelled).await?;
        stop_within(&store, "app", Duration::ZERO).await
    }
}
