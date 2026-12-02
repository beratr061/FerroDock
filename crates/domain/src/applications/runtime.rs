use ferrodock_core::{AppResult, Id};
use ferrodock_db::applications::ApplicationRecord;
use ferrodock_infra::docker::{
    APPLICATION_LABEL, DockerEngine, RestartState, WorkloadContainer, application_key,
    compose_down, compose_project,
};
use ferrodock_infra::proxy::ProxyRoutes;

use super::service::ApplicationService;
use crate::auth::Principal;
use crate::domains::is_compose;

#[derive(Debug, Clone)]
pub struct Runtime {
    pub docker: DockerEngine,
    pub proxy: ProxyRoutes,
}

impl ApplicationService {
    pub async fn containers(
        &self,
        principal: &Principal,
        id: Id,
    ) -> AppResult<Vec<WorkloadContainer>> {
        let record = self.owned(principal, id).await?;
        self.runtime
            .docker
            .application_workloads(&record.id.to_string())
            .await
    }

    pub async fn container_states(
        &self,
        principal: &Principal,
        id: Id,
    ) -> AppResult<Vec<(WorkloadContainer, RestartState)>> {
        let mut described = Vec::new();
        for container in self.containers(principal, id).await? {
            let state = self.runtime.docker.restart_state(&container.id).await;
            described.push((container, state));
        }
        Ok(described)
    }
}

impl Runtime {
    pub(super) async fn teardown(
        &self,
        record: &ApplicationRecord,
        remove_data: bool,
    ) -> AppResult<()> {
        let id = record.id;
        for container in self.docker.application_workloads(&id.to_string()).await? {
            self.docker.remove_workload(&container.id).await?;
        }
        if is_compose(record) {
            compose_down(&compose_project(id), remove_data).await?;
        }
        if remove_data {
            let owner = id.to_string();
            for volume in self
                .docker
                .labelled_volumes((APPLICATION_LABEL, &owner))
                .await?
            {
                self.docker.remove_volume(&volume).await?;
            }
        }
        self.proxy.publish(&application_key(id), &[]).await
    }
}
