use ferrodock_infra::docker::{RestartState, WorkloadContainer};
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct WorkloadDto {
    pub id: String,
    pub name: String,
    pub running: bool,
    pub deployment_id: Option<String>,
    pub restarts: i64,
    pub crash_looping: bool,
    pub last_exit_code: Option<i64>,
}

impl From<(WorkloadContainer, RestartState)> for WorkloadDto {
    fn from((container, state): (WorkloadContainer, RestartState)) -> Self {
        Self {
            id: container.id,
            name: container.name,
            running: container.running,
            deployment_id: container.deployment_id,
            restarts: state.restarts,
            crash_looping: state.crash_looping,
            last_exit_code: state.last_exit_code,
        }
    }
}
