use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use serde_json::Value;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{PgStore, db_error};
use crate::AuditRepo;
use crate::records::{AuditEntryRecord, AuditQuery, NewAuditEntry};

struct AuditRow {
    id: Uuid,
    actor_id: Option<Uuid>,
    actor_email: Option<String>,
    action: String,
    resource_type: String,
    resource_id: Option<Uuid>,
    metadata: Value,
    ip_address: Option<String>,
    created_at: OffsetDateTime,
}

impl From<AuditRow> for AuditEntryRecord {
    fn from(row: AuditRow) -> Self {
        Self {
            id: row.id.into(),
            actor_id: row.actor_id.map(Into::into),
            actor_email: row.actor_email,
            action: row.action,
            resource_type: row.resource_type,
            resource_id: row.resource_id.map(Into::into),
            metadata: row.metadata,
            ip_address: row.ip_address,
            created_at: row.created_at,
        }
    }
}

#[async_trait]
impl AuditRepo for PgStore {
    async fn record(&self, entry: NewAuditEntry) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO audit_logs
             (id, organization_id, actor_id, action, resource_type, resource_id, metadata, ip_address)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            Id::new().as_uuid(),
            entry.organization_id.map(|id| id.as_uuid()),
            entry.actor_id.map(|id| id.as_uuid()),
            entry.action,
            entry.resource_type,
            entry.resource_id.map(|id| id.as_uuid()),
            entry.metadata,
            entry.ip_address
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn list(
        &self,
        organization_id: Id,
        query: AuditQuery,
    ) -> AppResult<Vec<AuditEntryRecord>> {
        let rows = sqlx::query_as!(
            AuditRow,
            "SELECT a.id, a.actor_id, u.email AS \"actor_email?\", a.action, a.resource_type,
                    a.resource_id, a.metadata, a.ip_address, a.created_at
             FROM audit_logs a LEFT JOIN users u ON u.id = a.actor_id
             WHERE a.organization_id = $1
               AND ($2::text IS NULL OR a.resource_type = $2)
               AND ($3::uuid IS NULL OR a.actor_id = $3)
               AND ($4::uuid IS NULL OR (a.created_at, a.id) <
                    (SELECT created_at, id FROM audit_logs WHERE id = $4))
             ORDER BY a.created_at DESC, a.id DESC
             LIMIT $5",
            organization_id.as_uuid(),
            query.resource_type,
            query.actor_id.map(|id| id.as_uuid()),
            query.before.map(|id| id.as_uuid()),
            i64::from(query.limit)
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }
}
