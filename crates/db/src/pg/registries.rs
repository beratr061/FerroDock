use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{PgStore, db_error};
use crate::registries::{RegistryRecord, RegistryRepo};

struct RegistryRow {
    id: Uuid,
    organization_id: Uuid,
    server_id: Option<Uuid>,
    host: String,
    username: String,
    password_enc: String,
    created_at: OffsetDateTime,
}

impl From<RegistryRow> for RegistryRecord {
    fn from(row: RegistryRow) -> Self {
        Self {
            id: row.id.into(),
            organization_id: row.organization_id.into(),
            server_id: row.server_id.map(Into::into),
            host: row.host,
            username: row.username,
            password_enc: row.password_enc,
            created_at: row.created_at,
        }
    }
}

#[async_trait]
impl RegistryRepo for PgStore {
    async fn registries(&self, organization_id: Id) -> AppResult<Vec<RegistryRecord>> {
        let rows = sqlx::query_as!(
            RegistryRow,
            "SELECT id, organization_id, server_id, host, username, password_enc, created_at
             FROM registry_accounts WHERE organization_id = $1 ORDER BY host",
            organization_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn registry(&self, organization_id: Id, id: Id) -> AppResult<Option<RegistryRecord>> {
        let row = sqlx::query_as!(
            RegistryRow,
            "SELECT id, organization_id, server_id, host, username, password_enc, created_at
             FROM registry_accounts WHERE organization_id = $1 AND id = $2",
            organization_id.as_uuid(),
            id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(row.map(Into::into))
    }

    async fn save_registry(&self, registry: RegistryRecord) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO registry_accounts
             (id, organization_id, server_id, host, username, password_enc, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (id) DO UPDATE SET server_id = EXCLUDED.server_id,
                 host = EXCLUDED.host, username = EXCLUDED.username,
                 password_enc = EXCLUDED.password_enc",
            registry.id.as_uuid(),
            registry.organization_id.as_uuid(),
            registry.server_id.map(|id| id.as_uuid()),
            registry.host,
            registry.username,
            registry.password_enc,
            registry.created_at
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn delete_registry(&self, organization_id: Id, id: Id) -> AppResult<bool> {
        let deleted = sqlx::query!(
            "DELETE FROM registry_accounts WHERE organization_id = $1 AND id = $2",
            organization_id.as_uuid(),
            id.as_uuid()
        )
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(deleted.rows_affected() > 0)
    }
}
