use ferrodock_domain::audit::{AuditEntryRecord, AuditQuery};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

const DEFAULT_PAGE: u16 = 50;

#[derive(Debug, Serialize, ToSchema)]
pub struct AuditEntryDto {
    pub id: Uuid,
    pub actor_id: Option<Uuid>,
    pub actor_email: Option<String>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<Uuid>,
    #[schema(value_type = Object)]
    pub metadata: Value,
    pub ip_address: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AuditPageDto {
    pub entries: Vec<AuditEntryDto>,
    pub next_before: Option<Uuid>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AuditListQuery {
    pub resource_type: Option<String>,
    pub actor_id: Option<Uuid>,
    pub before: Option<Uuid>,
    pub limit: Option<u16>,
}

impl From<AuditEntryRecord> for AuditEntryDto {
    fn from(entry: AuditEntryRecord) -> Self {
        Self {
            id: entry.id.as_uuid(),
            actor_id: entry.actor_id.map(|id| id.as_uuid()),
            actor_email: entry.actor_email,
            action: entry.action,
            resource_type: entry.resource_type,
            resource_id: entry.resource_id.map(|id| id.as_uuid()),
            metadata: entry.metadata,
            ip_address: entry.ip_address,
            created_at: entry.created_at,
        }
    }
}

impl From<AuditListQuery> for AuditQuery {
    fn from(query: AuditListQuery) -> Self {
        Self {
            resource_type: query.resource_type.filter(|kind| !kind.is_empty()),
            actor_id: query.actor_id.map(Into::into),
            before: query.before.map(Into::into),
            limit: query.limit.unwrap_or(DEFAULT_PAGE),
        }
    }
}

impl AuditPageDto {
    pub fn new(entries: Vec<AuditEntryRecord>, more: bool) -> Self {
        let next_before = entries
            .last()
            .filter(|_| more)
            .map(|entry| entry.id.as_uuid());
        Self {
            entries: entries.into_iter().map(Into::into).collect(),
            next_before,
        }
    }
}
