use ferrodock_domain::monitoring::{Monitoring, MonitoringSettings, Reading, Span};
use ferrodock_infra::docker::ContainerStats;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Clone, Copy, Default, Deserialize, ToSchema)]
pub enum SpanDto {
    #[default]
    #[serde(rename = "1h")]
    Hour,
    #[serde(rename = "6h")]
    SixHours,
    #[serde(rename = "24h")]
    Day,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct MonitoringQuery {
    #[serde(default)]
    pub span: SpanDto,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct MonitoringSettingsDto {
    pub enabled: bool,
    pub cpu_percent: Option<u8>,
    pub memory_percent: Option<u8>,
    pub disk_percent: Option<u8>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ReadingDto {
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub taken_at: OffsetDateTime,
    pub cpu_percent: f32,
    pub memory_used: i64,
    pub memory_total: i64,
    pub disk_used: i64,
    pub disk_total: i64,
    pub received_per_second: Option<i64>,
    pub sent_per_second: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MonitoringDto {
    pub settings: MonitoringSettingsDto,
    pub step_seconds: i64,
    pub readings: Vec<ReadingDto>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ContainerStatsDto {
    pub id: String,
    pub name: String,
    pub cpu_percent: f64,
    pub memory_bytes: u64,
    pub memory_limit_bytes: u64,
    pub received_bytes: u64,
    pub sent_bytes: u64,
}

impl From<SpanDto> for Span {
    fn from(span: SpanDto) -> Self {
        match span {
            SpanDto::Hour => Self::Hour,
            SpanDto::SixHours => Self::SixHours,
            SpanDto::Day => Self::Day,
        }
    }
}

impl From<MonitoringSettingsDto> for MonitoringSettings {
    fn from(settings: MonitoringSettingsDto) -> Self {
        Self {
            enabled: settings.enabled,
            cpu_percent: settings.cpu_percent,
            memory_percent: settings.memory_percent,
            disk_percent: settings.disk_percent,
        }
    }
}

impl From<MonitoringSettings> for MonitoringSettingsDto {
    fn from(settings: MonitoringSettings) -> Self {
        Self {
            enabled: settings.enabled,
            cpu_percent: settings.cpu_percent,
            memory_percent: settings.memory_percent,
            disk_percent: settings.disk_percent,
        }
    }
}

impl From<Reading> for ReadingDto {
    fn from(reading: Reading) -> Self {
        Self {
            taken_at: reading.taken_at,
            cpu_percent: reading.cpu_percent,
            memory_used: reading.memory_used,
            memory_total: reading.memory_total,
            disk_used: reading.disk_used,
            disk_total: reading.disk_total,
            received_per_second: reading.received_per_second,
            sent_per_second: reading.sent_per_second,
        }
    }
}

impl MonitoringDto {
    pub fn over(span: Span, monitoring: Monitoring) -> Self {
        Self {
            settings: monitoring.settings.into(),
            step_seconds: span.step().whole_seconds(),
            readings: monitoring.readings.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<ContainerStats> for ContainerStatsDto {
    fn from(stats: ContainerStats) -> Self {
        Self {
            id: stats.id,
            name: stats.name,
            cpu_percent: stats.cpu_percent,
            memory_bytes: stats.memory_bytes,
            memory_limit_bytes: stats.memory_limit_bytes,
            received_bytes: stats.received_bytes,
            sent_bytes: stats.sent_bytes,
        }
    }
}
