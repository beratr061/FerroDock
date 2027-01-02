mod runner;

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::jobs::JobRecord;
use tokio::sync::{Notify, RwLock};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

pub use runner::{JobRunner, RunnerConfig};

pub type Activity = Arc<RwLock<()>>;

#[async_trait]
pub trait JobHandler: Send + Sync + 'static {
    fn kind(&self) -> &'static str;
    async fn run(&self, job: &JobRecord, cancel: CancellationToken) -> AppResult<()>;
    async fn finished(&self, _job: &JobRecord) {}
    async fn recover(&self, _job: &JobRecord) -> AppResult<()> {
        Ok(())
    }
    fn cancel_grace(&self) -> Option<Duration> {
        None
    }
    fn repeats_after_restart(&self) -> bool {
        true
    }
}

pub fn payload_id(job: &JobRecord, key: &str) -> AppResult<Id> {
    job.payload
        .get(key)
        .and_then(|value| value.as_str())
        .and_then(|value| Uuid::parse_str(value).ok())
        .map(Id::from)
        .ok_or_else(|| AppError::validation("JOB_PAYLOAD_INVALID"))
}

#[derive(Debug, Clone, Default)]
pub struct JobSignal(Arc<Notify>);

impl JobSignal {
    pub fn notify(&self) {
        self.0.notify_one();
    }

    pub async fn wait(&self, timeout: Duration) {
        let _ = tokio::time::timeout(timeout, self.0.notified()).await;
    }
}
