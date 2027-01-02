use bollard::models::{ContainerSummary, ContainerSummaryStateEnum};
use bollard::query_parameters::ListContainersOptionsBuilder;
use ferrodock_core::AppResult;

use super::databases::DATABASE_LABEL;
use super::workloads::APPLICATION_LABEL;
use super::{DockerEngine, docker_error};

const UNHEALTHY_MARK: &str = "(unhealthy)";
const CLEAN_EXIT_MARK: &str = "Exited (0)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerPhase {
    Running,
    Unhealthy,
    Restarting,
    Completed,
    Exited,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceContainer {
    pub owner: String,
    pub phase: ContainerPhase,
}

fn phase(state: Option<ContainerSummaryStateEnum>, status: &str) -> ContainerPhase {
    match state {
        Some(ContainerSummaryStateEnum::RUNNING) if status.contains(UNHEALTHY_MARK) => {
            ContainerPhase::Unhealthy
        }
        Some(ContainerSummaryStateEnum::RUNNING) => ContainerPhase::Running,
        Some(ContainerSummaryStateEnum::RESTARTING) => ContainerPhase::Restarting,
        _ if status.starts_with(CLEAN_EXIT_MARK) => ContainerPhase::Completed,
        _ => ContainerPhase::Exited,
    }
}

fn service_container(summary: ContainerSummary) -> Option<ServiceContainer> {
    let mut labels = summary.labels?;
    let owner = labels
        .remove(APPLICATION_LABEL)
        .or_else(|| labels.remove(DATABASE_LABEL))?;
    let status = summary.status.unwrap_or_default();
    Some(ServiceContainer {
        owner,
        phase: phase(summary.state, &status),
    })
}

impl DockerEngine {
    pub async fn service_containers(&self) -> AppResult<Vec<ServiceContainer>> {
        let options = ListContainersOptionsBuilder::new().all(true).build();
        let containers = self
            .client
            .list_containers(Some(options))
            .await
            .map_err(docker_error)?;
        Ok(containers
            .into_iter()
            .filter_map(service_container)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_phase_from_state_and_status() {
        let running = Some(ContainerSummaryStateEnum::RUNNING);
        let exited = Some(ContainerSummaryStateEnum::EXITED);
        let cases = [
            (running, "Up 2 hours (healthy)", ContainerPhase::Running),
            (running, "Up 2 hours (unhealthy)", ContainerPhase::Unhealthy),
            (
                Some(ContainerSummaryStateEnum::RESTARTING),
                "Restarting (1) 3 seconds ago",
                ContainerPhase::Restarting,
            ),
            (exited, "Exited (0) 1 minute ago", ContainerPhase::Completed),
            (exited, "Exited (137) 1 minute ago", ContainerPhase::Exited),
        ];
        for (state, status, expected) in cases {
            assert_eq!(phase(state, status), expected, "{status}");
        }
    }
}
