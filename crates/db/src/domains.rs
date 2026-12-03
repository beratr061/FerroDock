use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use serde::Deserialize;
use time::OffsetDateTime;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DomainOptions {
    pub strip_prefix: bool,
    pub redirect_www: bool,
    pub enabled: bool,
    pub certificate: String,
}

impl Default for DomainOptions {
    fn default() -> Self {
        Self {
            strip_prefix: false,
            redirect_www: false,
            enabled: true,
            certificate: "letsencrypt".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainRecord {
    pub id: Id,
    pub application_id: Id,
    pub host: String,
    pub path_prefix: String,
    pub container_port: u16,
    pub https: bool,
    pub service: Option<String>,
    pub basic_auth_user: Option<String>,
    pub basic_auth_hash: Option<String>,
    pub options: DomainOptions,
    pub maintenance: bool,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct NewDomain {
    pub id: Id,
    pub application_id: Id,
    pub host: String,
    pub path_prefix: String,
    pub container_port: u16,
    pub https: bool,
    pub service: Option<String>,
    pub basic_auth_user: Option<String>,
    pub basic_auth_hash: Option<String>,
    pub options: DomainOptions,
}

#[async_trait]
pub trait DomainRepo: Send + Sync + 'static {
    async fn create(&self, domain: NewDomain) -> AppResult<DomainRecord>;
    async fn update(&self, domain: NewDomain) -> AppResult<Option<DomainRecord>>;
    async fn list(&self, application_id: Id) -> AppResult<Vec<DomainRecord>>;
    async fn set_maintenance(&self, application_id: Id, id: Id, on: bool) -> AppResult<()>;
    async fn in_maintenance(&self, server_id: Option<Id>) -> AppResult<bool>;
    async fn delete(&self, application_id: Id, id: Id) -> AppResult<bool>;
}
