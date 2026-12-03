use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;

use crate::applications::NewApplication;

pub const PREVIEW_REMOVAL_JOB: &str = "preview.removal";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewSettings {
    pub enabled: bool,
    pub host_pattern: Option<String>,
    pub container_port: u16,
    pub service: Option<String>,
    pub https: bool,
    pub max_previews: u16,
    pub required_label: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PreviewRecord {
    pub application_id: Id,
    pub parent_id: Id,
    pub number: i64,
    pub title: String,
    pub web_url: String,
    pub commit_sha: String,
    pub comment_id: Option<String>,
    pub removing: bool,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct PreviewRequest {
    pub number: i64,
    pub title: String,
    pub web_url: String,
    pub commit_sha: String,
}

#[async_trait]
pub trait PreviewRepo: Send + Sync + 'static {
    async fn preview_settings(&self, application_id: Id) -> AppResult<Option<PreviewSettings>>;
    async fn save_preview_settings(
        &self,
        application_id: Id,
        settings: PreviewSettings,
    ) -> AppResult<()>;
    async fn previews(&self, parent_id: Id) -> AppResult<Vec<PreviewRecord>>;
    async fn preview(&self, application_id: Id) -> AppResult<Option<PreviewRecord>>;
    async fn create_preview(
        &self,
        parent_id: Id,
        application: NewApplication,
        request: PreviewRequest,
    ) -> AppResult<()>;
    async fn refresh_preview(&self, application_id: Id, request: PreviewRequest) -> AppResult<()>;
    async fn mark_removing(&self, application_id: Id) -> AppResult<()>;
    async fn set_comment(&self, application_id: Id, comment_id: &str) -> AppResult<()>;
    async fn active_jobs(&self, application_id: Id) -> AppResult<Vec<Id>>;
}
