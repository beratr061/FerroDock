use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::{Duration, OffsetDateTime};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitoringSettings {
    pub enabled: bool,
    pub cpu_percent: Option<u8>,
    pub memory_percent: Option<u8>,
    pub disk_percent: Option<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub taken_at: OffsetDateTime,
    pub cpu_percent: f32,
    pub memory_used: i64,
    pub memory_total: i64,
    pub disk_used: i64,
    pub disk_total: i64,
    pub received_per_second: Option<i64>,
    pub sent_per_second: Option<i64>,
}

#[async_trait]
pub trait MonitoringRepo: Send + Sync + 'static {
    async fn monitoring_settings(
        &self,
        server_id: Option<Id>,
    ) -> AppResult<Option<MonitoringSettings>>;
    async fn save_monitoring_settings(
        &self,
        server_id: Option<Id>,
        settings: MonitoringSettings,
    ) -> AppResult<()>;
    async fn record_reading(&self, server_id: Option<Id>, reading: Reading) -> AppResult<()>;
    async fn readings(
        &self,
        server_id: Option<Id>,
        since: OffsetDateTime,
        step: Duration,
    ) -> AppResult<Vec<Reading>>;
    async fn forget_readings(&self, before: OffsetDateTime) -> AppResult<()>;
}
