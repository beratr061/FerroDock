use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult, Id};

use super::{PgStore, db_error};
use crate::git_connections::{
    ConnectedApplication, GitConnectionRecord, GitConnectionRepo, GithubAppSetup, NewGitConnection,
};

#[async_trait]
impl GitConnectionRepo for PgStore {
    async fn connections(&self, organization_id: Id) -> AppResult<Vec<GitConnectionRecord>> {
        sqlx::query_as!(
            GitConnectionRecord,
            "SELECT id, organization_id, kind, name, base_url, app_url, credentials_enc,
             webhook_secret_enc, last_delivery_at, created_at
             FROM git_connections WHERE organization_id = $1 ORDER BY lower(name), id",
            organization_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)
    }

    async fn connection(&self, id: Id) -> AppResult<Option<GitConnectionRecord>> {
        sqlx::query_as!(
            GitConnectionRecord,
            "SELECT id, organization_id, kind, name, base_url, app_url, credentials_enc,
             webhook_secret_enc, last_delivery_at, created_at
             FROM git_connections WHERE id = $1",
            id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)
    }

    async fn add_connection(&self, new: NewGitConnection) -> AppResult<GitConnectionRecord> {
        sqlx::query!(
            "INSERT INTO git_connections (id, organization_id, kind, name, base_url, app_url,
             credentials_enc, webhook_secret_enc) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            new.id.as_uuid(),
            new.organization_id.as_uuid(),
            new.kind,
            new.name,
            new.base_url,
            new.app_url,
            new.credentials_enc,
            new.webhook_secret_enc
        )
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        self.connection(new.id)
            .await?
            .ok_or_else(|| AppError::not_found("GIT_CONNECTION_NOT_FOUND"))
    }

    async fn replace_credentials(&self, id: Id, credentials_enc: &str) -> AppResult<()> {
        sqlx::query!(
            "UPDATE git_connections SET credentials_enc = $2 WHERE id = $1",
            id.as_uuid(),
            credentials_enc
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn remove_connection(&self, id: Id) -> AppResult<()> {
        sqlx::query!("DELETE FROM git_connections WHERE id = $1", id.as_uuid())
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(db_error)
    }

    async fn record_connection_delivery(&self, id: Id) -> AppResult<()> {
        sqlx::query!(
            "UPDATE git_connections SET last_delivery_at = now() WHERE id = $1",
            id.as_uuid()
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn connected_applications(&self, id: Id) -> AppResult<Vec<ConnectedApplication>> {
        sqlx::query_as!(
            ConnectedApplication,
            "SELECT id AS application_id, git_url AS \"git_url!\"
             FROM applications
             WHERE git_connection_id = $1 AND source_kind = 'git' AND preview_of IS NULL
             ORDER BY id",
            id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)
    }

    async fn begin_setup(&self, setup: GithubAppSetup) -> AppResult<()> {
        sqlx::query!("DELETE FROM github_app_setups WHERE expires_at < now()")
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        sqlx::query!(
            "INSERT INTO github_app_setups (connection_id, organization_id, user_id,
             state_hash, expires_at) VALUES ($1, $2, $3, $4, $5)",
            setup.connection_id.as_uuid(),
            setup.organization_id.as_uuid(),
            setup.user_id.as_uuid(),
            setup.state_hash,
            setup.expires_at
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn take_setup(&self, user_id: Id, state_hash: &str) -> AppResult<Option<GithubAppSetup>> {
        sqlx::query_as!(
            GithubAppSetup,
            "DELETE FROM github_app_setups
             WHERE user_id = $1 AND state_hash = $2 AND expires_at > now()
             RETURNING connection_id, organization_id, user_id, state_hash, expires_at",
            user_id.as_uuid(),
            state_hash
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)
    }
}
