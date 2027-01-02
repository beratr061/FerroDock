use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;

use crate::jobs::{JobStatus, NewJob};

pub const DEPLOYMENT_JOB: &str = "deployment";
pub const LISTED_DEPLOYMENTS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeploymentKind {
    Deploy,
    Rollback,
}

impl DeploymentKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Deploy => "deploy",
            Self::Rollback => "rollback",
        }
    }

    pub fn parse(value: &str) -> Self {
        if value == "rollback" {
            Self::Rollback
        } else {
            Self::Deploy
        }
    }
}

#[derive(Debug, Clone)]
pub struct DeploymentRecord {
    pub id: Id,
    pub application_id: Id,
    pub job_id: Id,
    pub kind: DeploymentKind,
    pub rollback_of: Option<Id>,
    pub commit_sha: Option<String>,
    pub git_tag: Option<String>,
    pub image_ref: Option<String>,
    pub image_id: Option<String>,
    pub created_by: Option<Id>,
    pub created_at: OffsetDateTime,
    pub status: JobStatus,
    pub error_code: Option<String>,
    pub started_at: Option<OffsetDateTime>,
    pub finished_at: Option<OffsetDateTime>,
}

pub const SUPERSEDED: &str = "DEPLOYMENT_SUPERSEDED";
pub const DEFAULT_DRAIN_SECONDS: u16 = 5;
const DEFAULT_KEPT_IMAGES: u8 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeployTrigger {
    Push,
    Tag(String),
    Manual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeploySettings {
    pub watch_paths: Vec<String>,
    pub pre_deploy_command: Option<String>,
    pub post_deploy_command: Option<String>,
    pub drain_seconds: u16,
    pub kept_images: u8,
    pub trigger: DeployTrigger,
}

impl Default for DeploySettings {
    fn default() -> Self {
        Self {
            watch_paths: Vec::new(),
            pre_deploy_command: None,
            post_deploy_command: None,
            drain_seconds: DEFAULT_DRAIN_SECONDS,
            kept_images: DEFAULT_KEPT_IMAGES,
            trigger: DeployTrigger::Push,
        }
    }
}

#[derive(Debug)]
pub struct NewDeployment {
    pub id: Id,
    pub application_id: Id,
    pub kind: DeploymentKind,
    pub rollback_of: Option<Id>,
    pub created_by: Option<Id>,
    pub commit_sha: Option<String>,
    pub git_tag: Option<String>,
    pub job: NewJob,
}

#[derive(Debug, Clone)]
pub struct DeploymentArtifact {
    pub commit_sha: Option<String>,
    pub image_ref: String,
    pub image_id: String,
}

#[async_trait]
pub trait DeploymentRepo: Send + Sync + 'static {
    async fn create(&self, deployment: NewDeployment) -> AppResult<DeploymentRecord>;
    async fn record_skipped(
        &self,
        deployment: NewDeployment,
        reason: &str,
    ) -> AppResult<DeploymentRecord>;
    async fn is_active_commit(&self, application_id: Id, commit_sha: &str) -> AppResult<bool>;
    async fn settings(&self, application_id: Id) -> AppResult<DeploySettings>;
    async fn replace_settings(&self, application_id: Id, settings: DeploySettings)
    -> AppResult<()>;
    async fn list(&self, application_id: Id, limit: i64) -> AppResult<Vec<DeploymentRecord>>;
    async fn find(&self, id: Id) -> AppResult<Option<DeploymentRecord>>;
    async fn find_in_organization(
        &self,
        organization_id: Id,
        id: Id,
    ) -> AppResult<Option<DeploymentRecord>>;
    async fn record_artifact(&self, id: Id, artifact: DeploymentArtifact) -> AppResult<()>;
    async fn last_tag(&self, application_id: Id) -> AppResult<Option<String>>;
    async fn successful(&self, application_id: Id) -> AppResult<Vec<DeploymentRecord>>;
}
