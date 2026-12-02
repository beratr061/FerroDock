use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;

use crate::databases::ResourceLimits;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountRecord {
    pub kind: String,
    pub source: String,
    pub target: String,
    pub read_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortRecord {
    pub published: u16,
    pub target: u16,
    pub protocol: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeConfigRecord {
    pub mounts: Vec<MountRecord>,
    pub ports: Vec<PortRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthCheckRecord {
    pub kind: String,
    pub target: String,
    pub port: Option<u16>,
    pub interval_seconds: u16,
    pub timeout_seconds: u16,
    pub retries: u16,
    pub start_period_seconds: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerOptions {
    pub run_init: bool,
    pub gpus: bool,
    pub shm_size_mb: Option<u32>,
    pub nofile_limit: Option<u32>,
    pub extra_hosts: Vec<String>,
    pub cap_add: Vec<String>,
    pub cap_drop: Vec<String>,
}

impl Default for ContainerOptions {
    fn default() -> Self {
        Self {
            run_init: true,
            gpus: false,
            shm_size_mb: None,
            nofile_limit: None,
            extra_hosts: Vec::new(),
            cap_add: Vec::new(),
            cap_drop: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FileRecord {
    pub path: String,
    pub content_enc: String,
    pub size_bytes: i32,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug)]
pub struct NewFile {
    pub path: String,
    pub content_enc: String,
    pub size_bytes: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkloadRecord {
    pub limits: ResourceLimits,
    pub stop_grace_seconds: u16,
    pub health: Option<HealthCheckRecord>,
    pub options: ContainerOptions,
}

pub const DEFAULT_STOP_GRACE_SECONDS: u16 = 15;

impl Default for WorkloadRecord {
    fn default() -> Self {
        Self {
            limits: ResourceLimits::default(),
            stop_grace_seconds: DEFAULT_STOP_GRACE_SECONDS,
            health: None,
            options: ContainerOptions::default(),
        }
    }
}

#[async_trait]
pub trait RuntimeConfigRepo: Send + Sync + 'static {
    async fn runtime_config(&self, application_id: Id) -> AppResult<RuntimeConfigRecord>;
    async fn replace_runtime_config(
        &self,
        application_id: Id,
        config: RuntimeConfigRecord,
    ) -> AppResult<()>;
    async fn files(&self, application_id: Id) -> AppResult<Vec<FileRecord>>;
    async fn save_file(&self, application_id: Id, file: NewFile) -> AppResult<()>;
    async fn delete_file(&self, application_id: Id, path: &str) -> AppResult<bool>;
    async fn workload(&self, application_id: Id) -> AppResult<WorkloadRecord>;
    async fn replace_workload(&self, application_id: Id, workload: WorkloadRecord)
    -> AppResult<()>;
}
