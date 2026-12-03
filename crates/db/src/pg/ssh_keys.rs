use ferrodock_core::{AppResult, Id};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use super::db_error;
use crate::servers::SshKeyRecord;

struct KeyRow {
    id: Uuid,
    organization_id: Uuid,
    name: String,
    public_key: String,
    private_enc: String,
    last_used_at: Option<OffsetDateTime>,
    created_at: OffsetDateTime,
}

impl From<KeyRow> for SshKeyRecord {
    fn from(row: KeyRow) -> Self {
        Self {
            id: row.id.into(),
            organization_id: row.organization_id.into(),
            name: row.name,
            public_key: row.public_key,
            private_enc: row.private_enc,
            last_used_at: row.last_used_at,
            created_at: row.created_at,
        }
    }
}

pub(super) async fn list(pool: &PgPool, organization_id: Id) -> AppResult<Vec<SshKeyRecord>> {
    sqlx::query_as!(
        KeyRow,
        "SELECT id, organization_id, name, public_key, private_enc, last_used_at, created_at
         FROM ssh_keys WHERE organization_id = $1 ORDER BY name",
        organization_id.as_uuid()
    )
    .fetch_all(pool)
    .await
    .map(|rows| rows.into_iter().map(Into::into).collect())
    .map_err(db_error)
}

pub(super) async fn find(
    pool: &PgPool,
    organization_id: Id,
    id: Id,
) -> AppResult<Option<SshKeyRecord>> {
    sqlx::query_as!(
        KeyRow,
        "SELECT id, organization_id, name, public_key, private_enc, last_used_at, created_at
         FROM ssh_keys WHERE organization_id = $1 AND id = $2",
        organization_id.as_uuid(),
        id.as_uuid()
    )
    .fetch_optional(pool)
    .await
    .map(|row| row.map(Into::into))
    .map_err(db_error)
}

pub(super) async fn insert(pool: &PgPool, key: SshKeyRecord) -> AppResult<()> {
    sqlx::query!(
        "INSERT INTO ssh_keys (id, organization_id, name, public_key, private_enc)
         VALUES ($1, $2, $3, $4, $5)",
        key.id.as_uuid(),
        key.organization_id.as_uuid(),
        key.name,
        key.public_key,
        key.private_enc
    )
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(db_error)
}

pub(super) async fn delete(pool: &PgPool, organization_id: Id, id: Id) -> AppResult<bool> {
    sqlx::query!(
        "DELETE FROM ssh_keys k WHERE k.organization_id = $1 AND k.id = $2
         AND NOT EXISTS (SELECT 1 FROM servers s WHERE s.ssh_key_id = k.id)",
        organization_id.as_uuid(),
        id.as_uuid()
    )
    .execute(pool)
    .await
    .map(|deleted| deleted.rows_affected() > 0)
    .map_err(db_error)
}
