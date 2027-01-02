use ferrodock_core::AppResult;
use ferrodock_db::applications::ApplicationRecord;
use ferrodock_db::jobs::JobRecord;
use ferrodock_domain::domains::{is_compose, publish_routes};
use ferrodock_infra::docker::WorkloadContainer;

use super::DeployHandler;

struct Aftermath<'a> {
    discard: Vec<&'a WorkloadContainer>,
    resume: Option<&'a WorkloadContainer>,
}

fn aftermath<'a>(
    containers: &'a [WorkloadContainer],
    active: Option<&str>,
    interrupted: &str,
) -> Aftermath<'a> {
    let is_active = |container: &WorkloadContainer| Some(container.name.as_str()) == active;
    Aftermath {
        discard: containers
            .iter()
            .filter(|container| container.deployment_id.as_deref() == Some(interrupted))
            .filter(|container| !is_active(container))
            .collect(),
        resume: containers
            .iter()
            .find(|container| is_active(container) && !container.running),
    }
}

impl DeployHandler {
    pub(super) async fn resume_service(&self, job: &JobRecord) -> AppResult<()> {
        let (_, deployment, application) = self.subject(job).await?;
        if is_compose(&application) {
            return Ok(());
        }
        let host = self.ctx.fleet.host(application.server_id).await?;
        let owner = application.id.to_string();
        let containers = host.docker.application_workloads(&owner).await?;
        let active = application.active_container.as_deref();
        let plan = aftermath(&containers, active, &deployment.id.to_string());
        if let Some(container) = plan.resume {
            host.docker.start_workload(&container.id).await?;
        }
        for container in plan.discard {
            host.docker.remove_workload(&container.id).await?;
        }
        self.republish(&application, &host.proxy).await
    }

    async fn republish(
        &self,
        application: &ApplicationRecord,
        proxy: &ferrodock_infra::proxy::ProxyRoutes,
    ) -> AppResult<()> {
        let domains = self.ctx.domains.list(application.id).await?;
        if domains.is_empty() {
            return Ok(());
        }
        publish_routes(proxy, application, domains).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn container(name: &str, deployment: &str, running: bool) -> WorkloadContainer {
        WorkloadContainer {
            id: format!("id-{name}"),
            name: name.to_owned(),
            deployment_id: Some(deployment.to_owned()),
            running,
        }
    }

    #[test]
    fn brings_the_live_version_back_and_drops_the_unfinished_one() {
        let containers = [container("old", "d1", false), container("new", "d2", true)];
        let plan = aftermath(&containers, Some("old"), "d2");
        assert_eq!(plan.resume.map(|found| found.name.as_str()), Some("old"));
        assert_eq!(plan.discard.len(), 1);
        assert_eq!(plan.discard[0].name, "new");
    }

    #[test]
    fn keeps_a_version_that_already_took_over() {
        let containers = [container("old", "d1", true), container("new", "d2", true)];
        let plan = aftermath(&containers, Some("new"), "d2");
        assert!(plan.resume.is_none() && plan.discard.is_empty());
    }
}
