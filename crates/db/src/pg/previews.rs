use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult, Id};

use super::application_writes::insert_application;
use super::{PgStore, db_error};
use crate::applications::NewApplication;
use crate::previews::{PreviewRecord, PreviewRepo, PreviewRequest, PreviewSettings};

#[async_trait]
impl PreviewRepo for PgStore {
    async fn preview_settings(&self, application_id: Id) -> AppResult<Option<PreviewSettings>> {
        let row = sqlx::query!(
            "SELECT enabled, host_pattern, container_port, service, https, max_previews,
             required_label FROM preview_settings WHERE application_id = $1",
            application_id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(|row| {
            Ok(PreviewSettings {
                enabled: row.enabled,
                host_pattern: row.host_pattern,
                container_port: u16::try_from(row.container_port).map_err(AppError::internal)?,
                service: row.service,
                https: row.https,
                max_previews: u16::try_from(row.max_previews).map_err(AppError::internal)?,
                required_label: row.required_label,
            })
        })
        .transpose()
    }

    async fn save_preview_settings(
        &self,
        application_id: Id,
        settings: PreviewSettings,
    ) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO preview_settings (application_id, enabled, host_pattern, container_port,
             service, https, max_previews, required_label) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (application_id) DO UPDATE SET enabled = $2, host_pattern = $3,
             container_port = $4, service = $5, https = $6, max_previews = $7, required_label = $8",
            application_id.as_uuid(),
            settings.enabled,
            settings.host_pattern,
            i32::from(settings.container_port),
            settings.service,
            settings.https,
            i32::from(settings.max_previews),
            settings.required_label
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn previews(&self, parent_id: Id) -> AppResult<Vec<PreviewRecord>> {
        sqlx::query_as!(
            PreviewRecord,
            "SELECT application_id, parent_id, number, title, web_url, commit_sha, comment_id,
             removing, created_at FROM application_previews
             WHERE parent_id = $1 ORDER BY number DESC",
            parent_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)
    }

    async fn preview(&self, application_id: Id) -> AppResult<Option<PreviewRecord>> {
        sqlx::query_as!(
            PreviewRecord,
            "SELECT application_id, parent_id, number, title, web_url, commit_sha, comment_id,
             removing, created_at FROM application_previews WHERE application_id = $1",
            application_id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)
    }

    async fn create_preview(
        &self,
        parent_id: Id,
        application: NewApplication,
        request: PreviewRequest,
    ) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        insert_application(&mut tx, &application).await?;
        sqlx::query!(
            "UPDATE applications SET preview_of = $2 WHERE id = $1",
            application.id.as_uuid(),
            parent_id.as_uuid()
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        sqlx::query!(
            "INSERT INTO application_previews (application_id, parent_id, number, title, web_url,
             commit_sha) VALUES ($1, $2, $3, $4, $5, $6)",
            application.id.as_uuid(),
            parent_id.as_uuid(),
            request.number,
            request.title,
            request.web_url,
            request.commit_sha
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)
    }

    async fn refresh_preview(&self, application_id: Id, request: PreviewRequest) -> AppResult<()> {
        sqlx::query!(
            "UPDATE application_previews SET title = $2, web_url = $3, commit_sha = $4,
             removing = false WHERE application_id = $1",
            application_id.as_uuid(),
            request.title,
            request.web_url,
            request.commit_sha
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn mark_removing(&self, application_id: Id) -> AppResult<()> {
        sqlx::query!(
            "UPDATE application_previews SET removing = true WHERE application_id = $1",
            application_id.as_uuid()
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn set_comment(&self, application_id: Id, comment_id: &str) -> AppResult<()> {
        sqlx::query!(
            "UPDATE application_previews SET comment_id = $2 WHERE application_id = $1",
            application_id.as_uuid(),
            comment_id
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn active_jobs(&self, application_id: Id) -> AppResult<Vec<Id>> {
        sqlx::query_scalar!(
            "SELECT j.id FROM deployments d JOIN jobs j ON j.id = d.job_id
             WHERE d.application_id = $1 AND j.status IN ('queued', 'running')",
            application_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map(|ids| ids.into_iter().map(Id::from).collect())
        .map_err(db_error)
    }
}
