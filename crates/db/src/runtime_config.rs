use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};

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
pub struct WorkloadRecord {
    pub limits: ResourceLimits,
    pub stop_grace_seconds: u16,
    pub health: Option<HealthCheckRecord>,
}

pub const DEFAULT_STOP_GRACE_SECONDS: u16 = 15;

impl Default for WorkloadRecord {
    fn default() -> Self {
        Self {
            limits: ResourceLimits::default(),
            stop_grace_seconds: DEFAULT_STOP_GRACE_SECONDS,
            health: None,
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
    async fn workload(&self, application_id: Id) -> AppResult<WorkloadRecord>;
    async fn replace_workload(&self, application_id: Id, workload: WorkloadRecord)
    -> AppResult<()>;
}
