use ferrodock_domain::databases::ResourceLimits;
use ferrodock_domain::runtime_config::{
    HealthCheckInput, HealthCheckRecord, HealthKind, WorkloadInput, WorkloadRecord,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::container_options::ContainerOptionsDto;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum HealthKindDto {
    Http,
    Command,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct HealthCheckDto {
    pub kind: HealthKindDto,
    #[schema(example = "/health")]
    pub target: String,
    pub port: Option<u16>,
    pub interval_seconds: u16,
    pub timeout_seconds: u16,
    pub retries: u16,
    pub start_period_seconds: u16,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct WorkloadSettingsDto {
    pub memory_limit_mb: Option<u32>,
    pub cpu_limit_millis: Option<u32>,
    pub stop_grace_seconds: u16,
    pub health: Option<HealthCheckDto>,
    #[serde(default)]
    pub options: ContainerOptionsDto,
}

impl From<HealthCheckRecord> for HealthCheckDto {
    fn from(check: HealthCheckRecord) -> Self {
        Self {
            kind: if check.kind == "http" {
                HealthKindDto::Http
            } else {
                HealthKindDto::Command
            },
            target: check.target,
            port: check.port,
            interval_seconds: check.interval_seconds,
            timeout_seconds: check.timeout_seconds,
            retries: check.retries,
            start_period_seconds: check.start_period_seconds,
        }
    }
}

impl From<WorkloadRecord> for WorkloadSettingsDto {
    fn from(workload: WorkloadRecord) -> Self {
        Self {
            memory_limit_mb: workload.limits.memory_mb,
            cpu_limit_millis: workload.limits.cpu_millis,
            stop_grace_seconds: workload.stop_grace_seconds,
            health: workload.health.map(Into::into),
            options: workload.options.into(),
        }
    }
}

impl From<HealthCheckDto> for HealthCheckInput {
    fn from(check: HealthCheckDto) -> Self {
        Self {
            kind: match check.kind {
                HealthKindDto::Http => HealthKind::Http,
                HealthKindDto::Command => HealthKind::Command,
            },
            target: check.target,
            port: check.port,
            interval_seconds: check.interval_seconds,
            timeout_seconds: check.timeout_seconds,
            retries: check.retries,
            start_period_seconds: check.start_period_seconds,
        }
    }
}

impl From<WorkloadSettingsDto> for WorkloadInput {
    fn from(request: WorkloadSettingsDto) -> Self {
        Self {
            limits: ResourceLimits {
                memory_mb: request.memory_limit_mb,
                cpu_millis: request.cpu_limit_millis,
            },
            stop_grace_seconds: request.stop_grace_seconds,
            health: request.health.map(Into::into),
            options: request.options.into(),
        }
    }
}
