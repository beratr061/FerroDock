use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BuildOptions {
    pub target: Option<String>,
    pub submodules: bool,
    pub spa: bool,
    pub isolated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitSourceRecord {
    pub url: String,
    pub branch: String,
    pub build_kind: String,
    pub build_path: String,
    pub build_context: String,
    pub options: BuildOptions,
    pub connection_id: Option<Id>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeSource {
    pub content: String,
    pub isolated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceRecord {
    Git(GitSourceRecord),
    Image(String),
    Compose(ComposeSource),
}

#[derive(Debug, Clone)]
pub struct DeployKeyRecord {
    pub public: String,
    pub private_enc: String,
}

#[derive(Debug, Clone)]
pub struct ApplicationRecord {
    pub id: Id,
    pub environment_id: Id,
    pub project_id: Id,
    pub name: String,
    pub slug: String,
    pub description: String,
    pub source: SourceRecord,
    pub deploy_key: Option<DeployKeyRecord>,
    pub strategy: String,
    pub active_container: Option<String>,
    pub compose_trusted: bool,
    pub request_log: bool,
    pub tags: Vec<String>,
    pub server_id: Option<Id>,
    pub preview_of: Option<Id>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

impl ApplicationRecord {
    pub fn settings_id(&self) -> Id {
        self.preview_of.unwrap_or(self.id)
    }
}

#[derive(Debug, Clone)]
pub struct ApplicationFields {
    pub name: String,
    pub description: String,
    pub source: SourceRecord,
    pub deploy_key: Option<DeployKeyRecord>,
    pub strategy: String,
}

#[derive(Debug)]
pub struct NewApplication {
    pub id: Id,
    pub environment_id: Id,
    pub server_id: Option<Id>,
    pub slug: String,
    pub fields: ApplicationFields,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCredentialRecord {
    pub username: String,
    pub token_enc: String,
}

#[async_trait]
pub trait ApplicationRepo: Send + Sync + 'static {
    async fn environment_project(
        &self,
        organization_id: Id,
        environment_id: Id,
    ) -> AppResult<Option<Id>>;
    async fn create(&self, application: NewApplication) -> AppResult<ApplicationRecord>;
    async fn list_for_project(
        &self,
        organization_id: Id,
        project_id: Id,
    ) -> AppResult<Vec<ApplicationRecord>>;
    async fn list_previews(
        &self,
        organization_id: Id,
        parent_id: Id,
    ) -> AppResult<Vec<ApplicationRecord>>;
    async fn find(&self, organization_id: Id, id: Id) -> AppResult<Option<ApplicationRecord>>;
    async fn update(&self, id: Id, fields: ApplicationFields) -> AppResult<ApplicationRecord>;
    async fn is_deploying(&self, id: Id) -> AppResult<bool>;
    async fn set_active_container(&self, id: Id, container: Option<&str>) -> AppResult<()>;
    async fn set_compose_trusted(&self, id: Id, trusted: bool) -> AppResult<()>;
    async fn set_request_log(&self, id: Id, enabled: bool) -> AppResult<()>;
    async fn delete(&self, id: Id) -> AppResult<bool>;
    async fn git_credential(&self, id: Id) -> AppResult<Option<GitCredentialRecord>>;
    async fn set_git_credential(
        &self,
        id: Id,
        credential: Option<GitCredentialRecord>,
    ) -> AppResult<()>;
}
