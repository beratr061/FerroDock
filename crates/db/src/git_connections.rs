use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;

#[derive(Debug, Clone)]
pub struct GitConnectionRecord {
    pub id: Id,
    pub organization_id: Id,
    pub kind: String,
    pub name: String,
    pub base_url: String,
    pub app_url: Option<String>,
    pub credentials_enc: String,
    pub webhook_secret_enc: String,
    pub last_delivery_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

#[derive(Debug)]
pub struct NewGitConnection {
    pub id: Id,
    pub organization_id: Id,
    pub kind: String,
    pub name: String,
    pub base_url: String,
    pub app_url: Option<String>,
    pub credentials_enc: String,
    pub webhook_secret_enc: String,
}

#[derive(Debug, Clone)]
pub struct GithubAppSetup {
    pub connection_id: Id,
    pub organization_id: Id,
    pub user_id: Id,
    pub state_hash: String,
    pub expires_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct ConnectedApplication {
    pub application_id: Id,
    pub git_url: String,
}

#[async_trait]
pub trait GitConnectionRepo: Send + Sync + 'static {
    async fn connections(&self, organization_id: Id) -> AppResult<Vec<GitConnectionRecord>>;
    async fn connection(&self, id: Id) -> AppResult<Option<GitConnectionRecord>>;
    async fn add_connection(&self, connection: NewGitConnection) -> AppResult<GitConnectionRecord>;
    async fn replace_credentials(&self, id: Id, credentials_enc: &str) -> AppResult<()>;
    async fn remove_connection(&self, id: Id) -> AppResult<()>;
    async fn record_connection_delivery(&self, id: Id) -> AppResult<()>;
    async fn connected_applications(&self, id: Id) -> AppResult<Vec<ConnectedApplication>>;
    async fn begin_setup(&self, setup: GithubAppSetup) -> AppResult<()>;
    async fn take_setup(&self, user_id: Id, state_hash: &str) -> AppResult<Option<GithubAppSetup>>;
}
