use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;

#[derive(Debug, Clone)]
pub struct RegistryRecord {
    pub id: Id,
    pub organization_id: Id,
    pub server_id: Option<Id>,
    pub host: String,
    pub username: String,
    pub password_enc: String,
    pub created_at: OffsetDateTime,
}

#[async_trait]
pub trait RegistryRepo: Send + Sync + 'static {
    async fn registries(&self, organization_id: Id) -> AppResult<Vec<RegistryRecord>>;
    async fn registry(&self, organization_id: Id, id: Id) -> AppResult<Option<RegistryRecord>>;
    async fn save_registry(&self, registry: RegistryRecord) -> AppResult<()>;
    async fn delete_registry(&self, organization_id: Id, id: Id) -> AppResult<bool>;
}
