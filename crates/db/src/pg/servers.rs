use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult, Id};
use sqlx::types::Json;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{PgStore, db_error, ssh_keys};
use crate::servers::{
    ServerCheck, ServerRecord, ServerRepo, ServerReport, ServerStatus, SshKeyRecord,
};

struct ServerRow {
    id: Uuid,
    organization_id: Uuid,
    name: String,
    host: String,
    port: i32,
    username: String,
    ssh_key_id: Uuid,
    host_key: Option<String>,
    address: Option<String>,
    status: String,
    error_code: Option<String>,
    report: Option<Json<ServerReport>>,
    proxy_enabled: bool,
    terminal_enabled: bool,
    checked_at: Option<OffsetDateTime>,
    created_at: OffsetDateTime,
}

impl TryFrom<ServerRow> for ServerRecord {
    type Error = AppError;

    fn try_from(row: ServerRow) -> AppResult<Self> {
        Ok(Self {
            id: row.id.into(),
            organization_id: row.organization_id.into(),
            name: row.name,
            host: row.host,
            port: u16::try_from(row.port).map_err(AppError::internal)?,
            username: row.username,
            ssh_key_id: row.ssh_key_id.into(),
            host_key: row.host_key,
            address: row.address,
            status: ServerStatus::parse(&row.status),
            error_code: row.error_code,
            report: row.report.map(|report| report.0),
            proxy_enabled: row.proxy_enabled,
            terminal_enabled: row.terminal_enabled,
            checked_at: row.checked_at,
            created_at: row.created_at,
        })
    }
}

impl PgStore {
    async fn matching_servers(
        &self,
        id: Option<Id>,
        organization_id: Option<Id>,
        watched: bool,
    ) -> AppResult<Vec<ServerRecord>> {
        let rows = sqlx::query_as!(
            ServerRow,
            "SELECT id, organization_id, name, host, port, username, ssh_key_id, host_key, address,
             status, error_code, report AS \"report: Json<ServerReport>\", proxy_enabled,
             terminal_enabled, checked_at, created_at
             FROM servers
             WHERE ($1::uuid IS NULL OR id = $1)
               AND ($2::uuid IS NULL OR organization_id = $2)
               AND (NOT $3 OR (host_key IS NOT NULL AND status IN ('ready', 'failed')))
             ORDER BY lower(name), id",
            id.map(|id| id.as_uuid()),
            organization_id.map(|id| id.as_uuid()),
            watched
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(ServerRecord::try_from).collect()
    }
}

#[async_trait]
impl ServerRepo for PgStore {
    async fn ssh_keys(&self, organization_id: Id) -> AppResult<Vec<SshKeyRecord>> {
        ssh_keys::list(&self.pool, organization_id).await
    }

    async fn ssh_key(&self, organization_id: Id, id: Id) -> AppResult<Option<SshKeyRecord>> {
        ssh_keys::find(&self.pool, organization_id, id).await
    }

    async fn add_ssh_key(&self, key: SshKeyRecord) -> AppResult<()> {
        ssh_keys::insert(&self.pool, key).await
    }

    async fn delete_ssh_key(&self, organization_id: Id, id: Id) -> AppResult<bool> {
        ssh_keys::delete(&self.pool, organization_id, id).await
    }

    async fn servers(&self, organization_id: Id) -> AppResult<Vec<ServerRecord>> {
        self.matching_servers(None, Some(organization_id), false)
            .await
    }

    async fn watched_servers(&self) -> AppResult<Vec<ServerRecord>> {
        self.matching_servers(None, None, true).await
    }

    async fn server(&self, id: Id) -> AppResult<Option<ServerRecord>> {
        let found = self.matching_servers(Some(id), None, false).await?;
        Ok(found.into_iter().next())
    }

    async fn save_server(&self, server: ServerRecord) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO servers (id, organization_id, name, host, port, username, ssh_key_id,
             host_key, status, proxy_enabled, terminal_enabled)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
             ON CONFLICT (id) DO UPDATE SET name = $3, host = $4, port = $5, username = $6,
             ssh_key_id = $7, host_key = $8, status = $9, proxy_enabled = $10,
             terminal_enabled = $11,
             error_code = CASE WHEN $9 = 'new' THEN NULL ELSE servers.error_code END",
            server.id.as_uuid(),
            server.organization_id.as_uuid(),
            server.name,
            server.host,
            i32::from(server.port),
            server.username,
            server.ssh_key_id.as_uuid(),
            server.host_key,
            server.status.as_str(),
            server.proxy_enabled,
            server.terminal_enabled
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn record_check(&self, id: Id, check: ServerCheck) -> AppResult<()> {
        sqlx::query!(
            "WITH checked AS (
                 UPDATE servers SET status = $2, error_code = $3,
                     host_key = COALESCE(host_key, $4), address = COALESCE($5, address),
                     report = COALESCE($6, report), checked_at = now()
                 WHERE id = $1 RETURNING ssh_key_id)
             UPDATE ssh_keys SET last_used_at = now()
             WHERE id IN (SELECT ssh_key_id FROM checked) AND $5::text IS NOT NULL",
            id.as_uuid(),
            check.status.as_str(),
            check.error_code,
            check.host_key,
            check.address,
            check.report.map(Json) as _
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn begin_setup(&self, id: Id) -> AppResult<bool> {
        sqlx::query!(
            "UPDATE servers SET status = 'preparing', error_code = NULL
             WHERE id = $1 AND status <> 'preparing'",
            id.as_uuid()
        )
        .execute(&self.pool)
        .await
        .map(|updated| updated.rows_affected() > 0)
        .map_err(db_error)
    }

    async fn fail_interrupted_setups(&self, error_code: &str) -> AppResult<()> {
        sqlx::query!(
            "UPDATE servers SET status = 'failed', error_code = $1 WHERE status = 'preparing'",
            error_code
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn workload_count(&self, server_id: Id) -> AppResult<i64> {
        sqlx::query_scalar!(
            "SELECT (SELECT count(*) FROM applications WHERE server_id = $1)
                  + (SELECT count(*) FROM databases WHERE server_id = $1) AS \"count!\"",
            server_id.as_uuid()
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)
    }

    async fn delete_server(&self, id: Id) -> AppResult<bool> {
        sqlx::query!("DELETE FROM servers WHERE id = $1", id.as_uuid())
            .execute(&self.pool)
            .await
            .map(|deleted| deleted.rows_affected() > 0)
            .map_err(db_error)
    }

    async fn panel_terminal(&self) -> AppResult<bool> {
        sqlx::query_scalar!("SELECT terminal_enabled FROM panel_host")
            .fetch_optional(&self.pool)
            .await
            .map(|enabled| enabled.unwrap_or(false))
            .map_err(db_error)
    }

    async fn set_panel_terminal(&self, enabled: bool) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO panel_host (terminal_enabled) VALUES ($1)
             ON CONFLICT (singleton) DO UPDATE SET terminal_enabled = $1",
            enabled
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }
}
