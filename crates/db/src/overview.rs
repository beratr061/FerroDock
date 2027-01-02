use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;

use crate::deployments::DeploymentRecord;
use crate::jobs::JobStatus;

#[derive(Debug, Clone)]
pub struct ServiceOverview {
    pub id: Id,
    pub project_id: Id,
    pub environment_id: Id,
    pub server_id: Option<Id>,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct ApplicationOverview {
    pub service: ServiceOverview,
    pub source_kind: String,
    pub location: String,
    pub tags: Vec<String>,
    pub address: Option<String>,
    pub last_status: Option<JobStatus>,
    pub last_deployed_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone)]
pub struct DatabaseOverview {
    pub service: ServiceOverview,
    pub engine: String,
    pub version: String,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct RecentDeployment {
    pub deployment: DeploymentRecord,
    pub application_name: String,
    pub project_id: Id,
    pub project_name: String,
    pub environment_name: String,
}

#[async_trait]
pub trait OverviewRepo: Send + Sync + 'static {
    async fn applications(&self, organization_id: Id) -> AppResult<Vec<ApplicationOverview>>;
    async fn databases(&self, organization_id: Id) -> AppResult<Vec<DatabaseOverview>>;
    async fn recent_deployments(
        &self,
        organization_id: Id,
        projects: Option<&[Id]>,
        limit: i64,
    ) -> AppResult<Vec<RecentDeployment>>;
}
