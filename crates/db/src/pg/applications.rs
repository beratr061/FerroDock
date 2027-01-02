use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult, Id};
use sqlx::types::Json;

use super::application_rows::{ApplicationRow, into_records};
use super::application_writes::{insert_application, update_application};
use super::{PgStore, db_error, git_credentials};
use crate::applications::{
    ApplicationFields, ApplicationRecord, ApplicationRepo, BuildOptions, GitCredentialRecord,
    NewApplication,
};

#[async_trait]
impl ApplicationRepo for PgStore {
    async fn environment_project(
        &self,
        organization_id: Id,
        environment_id: Id,
    ) -> AppResult<Option<Id>> {
        sqlx::query_scalar!(
            "SELECT e.project_id FROM environments e JOIN projects p ON p.id = e.project_id
             WHERE e.id = $1 AND p.organization_id = $2",
            environment_id.as_uuid(),
            organization_id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map(|id| id.map(Id::from))
        .map_err(db_error)
    }

    async fn create(&self, application: NewApplication) -> AppResult<ApplicationRecord> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        insert_application(&mut tx, &application).await?;
        tx.commit().await.map_err(db_error)?;
        self.load(application.id).await
    }

    async fn list_for_project(
        &self,
        organization_id: Id,
        project_id: Id,
    ) -> AppResult<Vec<ApplicationRecord>> {
        let rows = sqlx::query_as!(
            ApplicationRow,
            "SELECT a.id, a.environment_id, e.project_id, a.name, a.slug, a.description,
             a.source_kind, a.git_url, a.git_branch, a.build_kind, a.build_path, a.build_context,
             a.build_options AS \"build_options: Json<BuildOptions>\",
             a.git_connection_id, a.image, a.compose_content,
             ARRAY(SELECT t.name FROM application_tags t WHERE t.application_id = a.id ORDER BY t.name)
                AS \"tags!\",
             a.deploy_key_public, a.deploy_key_private_enc, a.strategy,
             a.active_container, a.compose_trusted, a.request_log, a.server_id,
             a.preview_of, a.created_at, a.updated_at
             FROM applications a
             JOIN environments e ON e.id = a.environment_id
             JOIN projects p ON p.id = e.project_id
             WHERE p.organization_id = $1 AND p.id = $2 AND a.preview_of IS NULL
             ORDER BY lower(a.name), a.id",
            organization_id.as_uuid(),
            project_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        into_records(rows)
    }

    async fn list_previews(
        &self,
        organization_id: Id,
        parent_id: Id,
    ) -> AppResult<Vec<ApplicationRecord>> {
        let rows = sqlx::query_as!(
            ApplicationRow,
            "SELECT a.id, a.environment_id, e.project_id, a.name, a.slug, a.description,
             a.source_kind, a.git_url, a.git_branch, a.build_kind, a.build_path, a.build_context,
             a.build_options AS \"build_options: Json<BuildOptions>\",
             a.git_connection_id, a.image, a.compose_content,
             ARRAY(SELECT t.name FROM application_tags t WHERE t.application_id = a.id ORDER BY t.name)
                AS \"tags!\",
             a.deploy_key_public, a.deploy_key_private_enc, a.strategy,
             a.active_container, a.compose_trusted, a.request_log, a.server_id,
             a.preview_of, a.created_at, a.updated_at
             FROM applications a
             JOIN environments e ON e.id = a.environment_id
             JOIN projects p ON p.id = e.project_id
             WHERE p.organization_id = $1 AND a.preview_of = $2
             ORDER BY a.id",
            organization_id.as_uuid(),
            parent_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        into_records(rows)
    }

    async fn find(&self, organization_id: Id, id: Id) -> AppResult<Option<ApplicationRecord>> {
        let row = sqlx::query_as!(
            ApplicationRow,
            "SELECT a.id, a.environment_id, e.project_id, a.name, a.slug, a.description,
             a.source_kind, a.git_url, a.git_branch, a.build_kind, a.build_path, a.build_context,
             a.build_options AS \"build_options: Json<BuildOptions>\",
             a.git_connection_id, a.image, a.compose_content,
             ARRAY(SELECT t.name FROM application_tags t WHERE t.application_id = a.id ORDER BY t.name)
                AS \"tags!\",
             a.deploy_key_public, a.deploy_key_private_enc, a.strategy,
             a.active_container, a.compose_trusted, a.request_log, a.server_id,
             a.preview_of, a.created_at, a.updated_at
             FROM applications a
             JOIN environments e ON e.id = a.environment_id
             JOIN projects p ON p.id = e.project_id
             WHERE p.organization_id = $1 AND a.id = $2",
            organization_id.as_uuid(),
            id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(ApplicationRecord::try_from).transpose()
    }

    async fn update(&self, id: Id, fields: ApplicationFields) -> AppResult<ApplicationRecord> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        update_application(&mut tx, id, &fields).await?;
        tx.commit().await.map_err(db_error)?;
        self.load(id).await
    }

    async fn is_deploying(&self, id: Id) -> AppResult<bool> {
        sqlx::query_scalar!(
            "SELECT EXISTS (SELECT 1 FROM deployments d JOIN jobs j ON j.id = d.job_id
                 WHERE d.application_id = $1 AND j.status IN ('queued', 'running'))
                 AS \"deploying!\"",
            id.as_uuid()
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)
    }

    async fn set_active_container(&self, id: Id, container: Option<&str>) -> AppResult<()> {
        sqlx::query!(
            "UPDATE applications SET active_container = $2 WHERE id = $1",
            id.as_uuid(),
            container
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn set_compose_trusted(&self, id: Id, trusted: bool) -> AppResult<()> {
        sqlx::query!(
            "UPDATE applications SET compose_trusted = $2, updated_at = now() WHERE id = $1",
            id.as_uuid(),
            trusted
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn set_request_log(&self, id: Id, enabled: bool) -> AppResult<()> {
        sqlx::query!(
            "UPDATE applications SET request_log = $2, updated_at = now() WHERE id = $1",
            id.as_uuid(),
            enabled
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn delete(&self, id: Id) -> AppResult<bool> {
        sqlx::query!("DELETE FROM applications WHERE id = $1", id.as_uuid())
            .execute(&self.pool)
            .await
            .map(|result| result.rows_affected() > 0)
            .map_err(db_error)
    }

    async fn git_credential(&self, id: Id) -> AppResult<Option<GitCredentialRecord>> {
        git_credentials::find(&self.pool, id).await
    }

    async fn set_git_credential(
        &self,
        id: Id,
        credential: Option<GitCredentialRecord>,
    ) -> AppResult<()> {
        git_credentials::replace(&self.pool, id, credential).await
    }
}

impl PgStore {
    pub(super) async fn load(&self, id: Id) -> AppResult<ApplicationRecord> {
        let row = sqlx::query_as!(
            ApplicationRow,
            "SELECT a.id, a.environment_id, e.project_id, a.name, a.slug, a.description,
             a.source_kind, a.git_url, a.git_branch, a.build_kind, a.build_path, a.build_context,
             a.build_options AS \"build_options: Json<BuildOptions>\",
             a.git_connection_id, a.image, a.compose_content,
             ARRAY(SELECT t.name FROM application_tags t WHERE t.application_id = a.id ORDER BY t.name)
                AS \"tags!\",
             a.deploy_key_public, a.deploy_key_private_enc, a.strategy,
             a.active_container, a.compose_trusted, a.request_log, a.server_id,
             a.preview_of, a.created_at, a.updated_at
             FROM applications a JOIN environments e ON e.id = a.environment_id
             WHERE a.id = $1",
            id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?
        .ok_or_else(|| AppError::not_found("APPLICATION_NOT_FOUND"))?;
        ApplicationRecord::try_from(row)
    }
}
