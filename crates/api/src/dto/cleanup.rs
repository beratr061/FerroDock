use ferrodock_domain::cleanup::{
    CleanupInput, CleanupOverview, CleanupRunRecord, CleanupScope, CleanupTrigger,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::deployments::DeploymentStatusDto;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CleanupScopeDto {
    Containers,
    Images,
    BuildCache,
    Networks,
    Volumes,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CleanupTriggerDto {
    Schedule,
    Manual,
    Disk,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CleanupSettingsRequest {
    pub enabled: bool,
    pub schedule: String,
    pub timezone: String,
    pub scopes: Vec<CleanupScopeDto>,
    pub disk_percent: u8,
    pub clean_when_full: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CleanupRequest {
    pub scopes: Vec<CleanupScopeDto>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DiskUsageDto {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_percent: u8,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CleanupRunDto {
    pub id: Uuid,
    pub trigger: CleanupTriggerDto,
    pub scopes: Vec<CleanupScopeDto>,
    pub status: DeploymentStatusDto,
    pub error_code: Option<String>,
    pub reclaimed_bytes: Option<i64>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub finished_at: Option<OffsetDateTime>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CleanupOverviewDto {
    pub enabled: bool,
    pub schedule: String,
    pub timezone: String,
    pub scopes: Vec<CleanupScopeDto>,
    pub disk_percent: u8,
    pub clean_when_full: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub next_run_at: Option<OffsetDateTime>,
    pub disk: Option<DiskUsageDto>,
    pub runs: Vec<CleanupRunDto>,
}

impl From<CleanupScope> for CleanupScopeDto {
    fn from(scope: CleanupScope) -> Self {
        match scope {
            CleanupScope::Containers => Self::Containers,
            CleanupScope::Images => Self::Images,
            CleanupScope::BuildCache => Self::BuildCache,
            CleanupScope::Networks => Self::Networks,
            CleanupScope::Volumes => Self::Volumes,
        }
    }
}

impl From<CleanupScopeDto> for CleanupScope {
    fn from(scope: CleanupScopeDto) -> Self {
        match scope {
            CleanupScopeDto::Containers => Self::Containers,
            CleanupScopeDto::Images => Self::Images,
            CleanupScopeDto::BuildCache => Self::BuildCache,
            CleanupScopeDto::Networks => Self::Networks,
            CleanupScopeDto::Volumes => Self::Volumes,
        }
    }
}

fn all<A: Into<B>, B>(scopes: Vec<A>) -> Vec<B> {
    scopes.into_iter().map(Into::into).collect()
}

impl CleanupRequest {
    pub fn scopes(self) -> Vec<CleanupScope> {
        all(self.scopes)
    }
}

impl From<CleanupSettingsRequest> for CleanupInput {
    fn from(request: CleanupSettingsRequest) -> Self {
        Self {
            enabled: request.enabled,
            schedule: request.schedule,
            timezone: request.timezone,
            scopes: all(request.scopes),
            disk_percent: request.disk_percent,
            clean_when_full: request.clean_when_full,
        }
    }
}

impl From<CleanupRunRecord> for CleanupRunDto {
    fn from(run: CleanupRunRecord) -> Self {
        Self {
            id: run.id.as_uuid(),
            trigger: match run.trigger {
                CleanupTrigger::Schedule => CleanupTriggerDto::Schedule,
                CleanupTrigger::Manual => CleanupTriggerDto::Manual,
                CleanupTrigger::Disk => CleanupTriggerDto::Disk,
            },
            scopes: all(run.scopes),
            status: run.status.into(),
            error_code: run.error_code,
            reclaimed_bytes: run.reclaimed_bytes,
            created_at: run.created_at,
            finished_at: run.finished_at,
        }
    }
}

impl From<CleanupOverview> for CleanupOverviewDto {
    fn from(overview: CleanupOverview) -> Self {
        let settings = overview.settings;
        Self {
            next_run_at: settings.enabled.then_some(settings.next_run_at),
            enabled: settings.enabled,
            schedule: settings.schedule,
            timezone: settings.timezone,
            scopes: all(settings.scopes),
            disk_percent: settings.disk_percent,
            clean_when_full: settings.clean_when_full,
            disk: overview.disk.map(|disk| DiskUsageDto {
                total_bytes: disk.total_bytes,
                available_bytes: disk.available_bytes,
                used_percent: disk.used_percent,
            }),
            runs: all(overview.runs),
        }
    }
}
