use async_trait::async_trait;
use ferrodock_core::AppResult;
use time::OffsetDateTime;

#[async_trait]
pub trait HistoryRepo: Send + Sync + 'static {
    async fn trim_deployments(&self, finished_before: OffsetDateTime) -> AppResult<u64>;
    async fn trim_jobs(&self, finished_before: OffsetDateTime) -> AppResult<u64>;
    async fn trim_backup_runs(&self, finished_before: OffsetDateTime) -> AppResult<u64>;
    async fn trim_audit(&self, created_before: OffsetDateTime) -> AppResult<u64>;
}
