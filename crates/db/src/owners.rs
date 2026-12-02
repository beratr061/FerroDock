use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};

#[derive(Debug, Clone)]
pub struct WorkloadOwner {
    pub id: Id,
    pub organization_id: Id,
    pub name: String,
    pub is_database: bool,
}

#[async_trait]
pub trait WorkloadOwnerRepo: Send + Sync + 'static {
    async fn workload_owner(&self, id: Id) -> AppResult<Option<WorkloadOwner>>;
    async fn runs_without_owner(&self, ids: &[Id]) -> AppResult<Vec<Id>>;
}
