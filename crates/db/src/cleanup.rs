use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;

use crate::jobs::{JobStatus, NewJob};

pub const CLEANUP_JOB: &str = "server.cleanup";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanupScope {
    Containers,
    Images,
    BuildCache,
    Networks,
    Volumes,
}

impl CleanupScope {
    pub const ALL: [Self; 5] = [
        Self::Containers,
        Self::Images,
        Self::BuildCache,
        Self::Networks,
        Self::Volumes,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Containers => "containers",
            Self::Images => "images",
            Self::BuildCache => "build_cache",
            Self::Networks => "networks",
            Self::Volumes => "volumes",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scope| scope.as_str() == value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanupTrigger {
    Schedule,
    Manual,
    Disk,
}

impl CleanupTrigger {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Schedule => "schedule",
            Self::Manual => "manual",
            Self::Disk => "disk",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "schedule" => Self::Schedule,
            "disk" => Self::Disk,
            _ => Self::Manual,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CleanupSettings {
    pub enabled: bool,
    pub schedule: String,
    pub timezone: String,
    pub scopes: Vec<CleanupScope>,
    pub disk_percent: u8,
    pub clean_when_full: bool,
    pub next_run_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct NewCleanupRun {
    pub id: Id,
    pub trigger: CleanupTrigger,
    pub scopes: Vec<CleanupScope>,
    pub job: NewJob,
}

#[derive(Debug, Clone)]
pub struct CleanupRunRecord {
    pub id: Id,
    pub trigger: CleanupTrigger,
    pub scopes: Vec<CleanupScope>,
    pub reclaimed_bytes: Option<i64>,
    pub status: JobStatus,
    pub error_code: Option<String>,
    pub created_at: OffsetDateTime,
    pub finished_at: Option<OffsetDateTime>,
}

#[async_trait]
pub trait CleanupRepo: Send + Sync + 'static {
    async fn cleanup_settings(&self) -> AppResult<Option<CleanupSettings>>;
    async fn save_cleanup_settings(&self, settings: CleanupSettings) -> AppResult<()>;
    async fn advance_cleanup(
        &self,
        expected: OffsetDateTime,
        next: OffsetDateTime,
    ) -> AppResult<bool>;
    async fn create_cleanup(&self, run: NewCleanupRun) -> AppResult<()>;
    async fn cleanups(&self) -> AppResult<Vec<CleanupRunRecord>>;
    async fn cleanup(&self, id: Id) -> AppResult<Option<CleanupRunRecord>>;
    async fn record_reclaimed(&self, id: Id, bytes: i64) -> AppResult<()>;
    async fn kept_images(&self) -> AppResult<Vec<String>>;
}
