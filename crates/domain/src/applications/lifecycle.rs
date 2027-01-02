use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_infra::docker::{DockerEngine, WorkloadContainer};
use futures_util::future::try_join_all;

use super::service::ApplicationService;
use crate::audit::Actor;
use crate::auth::Role;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationAction {
    Start,
    Stop,
    Restart,
}

impl ApplicationAction {
    fn audit_name(self) -> &'static str {
        match self {
            Self::Start => "application.started",
            Self::Stop => "application.stopped",
            Self::Restart => "application.restarted",
        }
    }
}

async fn apply(
    docker: &DockerEngine,
    container: &WorkloadContainer,
    action: ApplicationAction,
) -> AppResult<()> {
    if container.running && action != ApplicationAction::Start {
        docker.stop_workload(&container.id).await?;
    }
    if action == ApplicationAction::Stop {
        return Ok(());
    }
    docker.start_workload(&container.id).await
}

fn affected(
    containers: Vec<WorkloadContainer>,
    action: ApplicationAction,
) -> Vec<WorkloadContainer> {
    let any_running = containers.iter().any(|container| container.running);
    let only_running = action == ApplicationAction::Restart && any_running;
    containers
        .into_iter()
        .filter(|container| !only_running || container.running)
        .collect()
}

impl ApplicationService {
    pub async fn act(&self, actor: Actor<'_>, id: Id, action: ApplicationAction) -> AppResult<()> {
        actor.principal.require(Role::Developer)?;
        let record = self.owned(actor.principal, id).await?;
        if self.repo.is_deploying(id).await? {
            return Err(AppError::conflict("APPLICATION_DEPLOYING"));
        }
        let (host, containers) = self.workloads(actor.principal, id).await?;
        if containers.is_empty() {
            return Err(AppError::conflict("APPLICATION_NOT_DEPLOYED"));
        }
        let containers = affected(containers, action);
        let changes = containers
            .iter()
            .map(|container| apply(&host.docker, container, action));
        try_join_all(changes).await?;
        self.changed(actor, action.audit_name(), &record).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn container(id: &str, running: bool) -> WorkloadContainer {
        WorkloadContainer {
            id: id.to_owned(),
            name: id.to_owned(),
            deployment_id: None,
            running,
        }
    }

    fn touched(states: &[(&str, bool)], action: ApplicationAction) -> Vec<String> {
        let containers = states.iter().map(|(id, up)| container(id, *up)).collect();
        affected(containers, action)
            .into_iter()
            .map(|container| container.id)
            .collect()
    }

    #[test]
    fn a_restart_leaves_finished_containers_alone() {
        let mixed = [("web", true), ("migrate", false)];
        assert_eq!(touched(&mixed, ApplicationAction::Restart), ["web"]);
        assert_eq!(
            touched(&mixed, ApplicationAction::Start),
            ["web", "migrate"]
        );
        let down = [("web", false)];
        assert_eq!(touched(&down, ApplicationAction::Restart), ["web"]);
    }
}
