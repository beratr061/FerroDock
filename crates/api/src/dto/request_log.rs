use ferrodock_domain::domains::{AccessEntry, RequestFilter, RequestLog, StatusCounts};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct RequestLogQuery {
    #[param(minimum = 1, maximum = 5)]
    pub status_class: Option<u16>,
    #[param(max_length = 200)]
    pub text: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RequestLogRequest {
    pub enabled: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct StatusCountsDto {
    pub successful: u32,
    pub redirected: u32,
    pub refused: u32,
    pub failed: u32,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct LoggedRequestDto {
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub at: OffsetDateTime,
    pub method: String,
    pub host: String,
    pub path: String,
    pub status: u16,
    pub duration_ms: u64,
    pub size_bytes: u64,
    pub client: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RequestLogDto {
    pub enabled: bool,
    pub counts: StatusCountsDto,
    pub typical_ms: Option<u64>,
    pub slow_ms: Option<u64>,
    pub entries: Vec<LoggedRequestDto>,
}

impl From<RequestLogQuery> for RequestFilter {
    fn from(query: RequestLogQuery) -> Self {
        Self {
            status_class: query.status_class,
            text: query.text.filter(|text| !text.is_empty()),
        }
    }
}

impl From<StatusCounts> for StatusCountsDto {
    fn from(counts: StatusCounts) -> Self {
        Self {
            successful: counts.successful,
            redirected: counts.redirected,
            refused: counts.refused,
            failed: counts.failed,
        }
    }
}

impl From<AccessEntry> for LoggedRequestDto {
    fn from(entry: AccessEntry) -> Self {
        Self {
            at: entry.at,
            method: entry.method,
            host: entry.host,
            path: entry.path,
            status: entry.status,
            duration_ms: entry.duration_ms,
            size_bytes: entry.size_bytes,
            client: entry.client,
        }
    }
}

impl From<RequestLog> for RequestLogDto {
    fn from(log: RequestLog) -> Self {
        Self {
            enabled: log.enabled,
            counts: log.counts.into(),
            typical_ms: log.typical_ms,
            slow_ms: log.slow_ms,
            entries: log.entries.into_iter().map(Into::into).collect(),
        }
    }
}
