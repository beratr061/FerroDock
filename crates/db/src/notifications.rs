use std::time::Duration;

use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use serde_json::Value;
use time::OffsetDateTime;

#[derive(Debug, Clone)]
pub struct ChannelRecord {
    pub id: Id,
    pub organization_id: Id,
    pub name: String,
    pub settings: Value,
    pub secret_enc: Option<String>,
    pub events: Vec<String>,
    pub locale: String,
    pub enabled: bool,
    pub last_error_code: Option<String>,
    pub last_sent_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

#[async_trait]
pub trait NotificationRepo: Send + Sync + 'static {
    async fn channels(&self, organization_id: Id) -> AppResult<Vec<ChannelRecord>>;
    async fn channel(&self, organization_id: Id, id: Id) -> AppResult<Option<ChannelRecord>>;
    async fn save_channel(&self, channel: ChannelRecord) -> AppResult<()>;
    async fn delete_channel(&self, organization_id: Id, id: Id) -> AppResult<bool>;
    async fn subscribers(
        &self,
        organization_id: Option<Id>,
        event: &str,
    ) -> AppResult<Vec<ChannelRecord>>;
    async fn record_delivery(&self, id: Id, error_code: Option<&str>) -> AppResult<()>;
    async fn claim_throttle(&self, key: &str, every: Duration) -> AppResult<bool>;
}
