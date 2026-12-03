use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult, Id};
use sqlx::types::Json;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{PgStore, db_error};
use crate::domains::{DomainOptions, DomainRecord, DomainRepo, NewDomain};

struct DomainRow {
    id: Uuid,
    application_id: Uuid,
    host: String,
    path_prefix: String,
    container_port: i32,
    https: bool,
    service: Option<String>,
    basic_auth_user: Option<String>,
    basic_auth_hash: Option<String>,
    options: Json<DomainOptions>,
    maintenance: bool,
    created_at: OffsetDateTime,
}

impl TryFrom<DomainRow> for DomainRecord {
    type Error = AppError;

    fn try_from(row: DomainRow) -> AppResult<Self> {
        Ok(Self {
            id: row.id.into(),
            application_id: row.application_id.into(),
            host: row.host,
            path_prefix: row.path_prefix,
            container_port: u16::try_from(row.container_port).map_err(AppError::internal)?,
            https: row.https,
            service: row.service,
            basic_auth_user: row.basic_auth_user,
            basic_auth_hash: row.basic_auth_hash,
            options: row.options.0,
            maintenance: row.maintenance,
            created_at: row.created_at,
        })
    }
}

#[async_trait]
impl DomainRepo for PgStore {
    async fn create(&self, domain: NewDomain) -> AppResult<DomainRecord> {
        let row = sqlx::query_as!(
            DomainRow,
            "INSERT INTO domains (id, application_id, host, path_prefix, container_port, https, service,
                                  basic_auth_user, basic_auth_hash, strip_prefix, redirect_www, enabled,
                                  certificate)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
             RETURNING id, application_id, host, path_prefix, container_port, https, service,
                       basic_auth_user, basic_auth_hash,
                       jsonb_build_object('strip_prefix', strip_prefix, 'redirect_www', redirect_www,
                                          'enabled', enabled, 'certificate', certificate)
                       AS \"options!: Json<DomainOptions>\",
                       maintenance, created_at",
            domain.id.as_uuid(),
            domain.application_id.as_uuid(),
            domain.host,
            domain.path_prefix,
            i32::from(domain.container_port),
            domain.https,
            domain.service,
            domain.basic_auth_user,
            domain.basic_auth_hash,
            domain.options.strip_prefix,
            domain.options.redirect_www,
            domain.options.enabled,
            domain.options.certificate
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        row.try_into()
    }

    async fn update(&self, domain: NewDomain) -> AppResult<Option<DomainRecord>> {
        let row = sqlx::query_as!(
            DomainRow,
            "UPDATE domains SET host = $3, path_prefix = $4, container_port = $5, https = $6,
                    service = $7, basic_auth_user = $8, basic_auth_hash = $9, strip_prefix = $10,
                    redirect_www = $11, enabled = $12, certificate = $13
             WHERE id = $1 AND application_id = $2
             RETURNING id, application_id, host, path_prefix, container_port, https, service,
                       basic_auth_user, basic_auth_hash,
                       jsonb_build_object('strip_prefix', strip_prefix, 'redirect_www', redirect_www,
                                          'enabled', enabled, 'certificate', certificate)
                       AS \"options!: Json<DomainOptions>\",
                       maintenance, created_at",
            domain.id.as_uuid(),
            domain.application_id.as_uuid(),
            domain.host,
            domain.path_prefix,
            i32::from(domain.container_port),
            domain.https,
            domain.service,
            domain.basic_auth_user,
            domain.basic_auth_hash,
            domain.options.strip_prefix,
            domain.options.redirect_www,
            domain.options.enabled,
            domain.options.certificate
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(DomainRecord::try_from).transpose()
    }

    async fn list(&self, application_id: Id) -> AppResult<Vec<DomainRecord>> {
        let rows = sqlx::query_as!(
            DomainRow,
            "SELECT id, application_id, host, path_prefix, container_port, https, service,
                    basic_auth_user, basic_auth_hash,
                    jsonb_build_object('strip_prefix', strip_prefix, 'redirect_www', redirect_www,
                                       'enabled', enabled, 'certificate', certificate)
                    AS \"options!: Json<DomainOptions>\",
                    maintenance, created_at
             FROM domains WHERE application_id = $1 ORDER BY host, path_prefix",
            application_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        rows.into_iter().map(DomainRecord::try_from).collect()
    }

    async fn set_maintenance(&self, application_id: Id, id: Id, on: bool) -> AppResult<()> {
        sqlx::query!(
            "UPDATE domains SET maintenance = $3 WHERE application_id = $1 AND id = $2",
            application_id.as_uuid(),
            id.as_uuid(),
            on
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn in_maintenance(&self, server_id: Option<Id>) -> AppResult<bool> {
        sqlx::query_scalar!(
            "SELECT EXISTS (
                SELECT 1 FROM domains d JOIN applications a ON a.id = d.application_id
                WHERE d.maintenance AND a.server_id IS NOT DISTINCT FROM $1
             ) AS \"found!\"",
            server_id.map(|id| id.as_uuid())
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)
    }

    async fn delete(&self, application_id: Id, id: Id) -> AppResult<bool> {
        sqlx::query!(
            "DELETE FROM domains WHERE application_id = $1 AND id = $2",
            application_id.as_uuid(),
            id.as_uuid()
        )
        .execute(&self.pool)
        .await
        .map(|result| result.rows_affected() > 0)
        .map_err(db_error)
    }
}
