use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;

#[derive(Debug, Clone)]
pub struct VariableRecord {
    pub key: String,
    pub value_enc: String,
    pub secret: bool,
    pub scope: String,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct NewVariable {
    pub key: String,
    pub value_enc: String,
    pub secret: bool,
    pub scope: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedOwner {
    Organization(Id),
    Project(Id),
    Environment(Id),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VariableSet {
    pub application_id: Id,
    pub preview: bool,
}

#[async_trait]
pub trait VariableRepo: Send + Sync + 'static {
    async fn list(&self, set: VariableSet) -> AppResult<Vec<VariableRecord>>;
    async fn replace(&self, set: VariableSet, variables: Vec<NewVariable>) -> AppResult<()>;
    async fn add_missing(&self, set: VariableSet, variables: Vec<NewVariable>) -> AppResult<()>;
    async fn shared(&self, owner: SharedOwner) -> AppResult<Vec<VariableRecord>>;
    async fn replace_shared(
        &self,
        owner: SharedOwner,
        variables: Vec<NewVariable>,
    ) -> AppResult<()>;
}
