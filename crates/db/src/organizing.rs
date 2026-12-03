use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};

use crate::applications::{ApplicationRecord, NewApplication};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaggedApplication {
    pub tag: String,
    pub application_id: Id,
    pub project_id: Id,
}

#[async_trait]
pub trait OrganizingRepo: Send + Sync + 'static {
    async fn clone_application(
        &self,
        source: Id,
        copy: NewApplication,
    ) -> AppResult<ApplicationRecord>;
    async fn move_application(&self, id: Id, environment_id: Id) -> AppResult<()>;
    async fn move_database(&self, id: Id, environment_id: Id) -> AppResult<()>;
    async fn tagged(&self, organization_id: Id) -> AppResult<Vec<TaggedApplication>>;
    async fn set_tags(&self, application_id: Id, tags: &[String]) -> AppResult<()>;
}
