use std::path::PathBuf;
use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::{ApplicationRecord, SourceRecord};
use ferrodock_infra::docker::{
    APPLICATION_LABEL, DockerEngine, OVERRIDE_FILE, RestartState, WorkloadContainer,
    application_key, compose_directory, compose_down, compose_preview, compose_project,
};
use ferrodock_infra::git::contained_path;
use ferrodock_infra::proxy::ProxyRoutes;

use tokio::sync::Semaphore;

use super::service::ApplicationService;
use crate::auth::{Principal, Role};
use crate::domains::is_compose;

const PARALLEL_SURVEYS: usize = 2;

#[derive(Debug, Clone)]
pub struct Runtime {
    pub docker: DockerEngine,
    pub proxy: ProxyRoutes,
    pub data_dir: PathBuf,
    pub surveys: Arc<Semaphore>,
}

impl Runtime {
    pub fn new(docker: DockerEngine, proxy: ProxyRoutes, data_dir: PathBuf) -> Self {
        Self {
            docker,
            proxy,
            data_dir,
            surveys: Arc::new(Semaphore::new(PARALLEL_SURVEYS)),
        }
    }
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

impl ApplicationService {
    pub async fn compose_preview(&self, principal: &Principal, id: Id) -> AppResult<String> {
        principal.require(Role::Developer)?;
        let record = self.owned(principal, id).await?;
        let not_deployed = || AppError::validation("COMPOSE_NOT_DEPLOYED");
        let SourceRecord::Git(git) = &record.source else {
            return Err(not_deployed());
        };
        let directory = compose_directory(&self.runtime.data_dir, id);
        if !is_compose(&record) || !directory.join(OVERRIDE_FILE).exists() {
            return Err(not_deployed());
        }
        let file = contained_path(&directory, &git.build_path)?;
        compose_preview(&self.runtime.docker, id, &file, &directory).await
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
            self.docker.close_isolated_network(id).await?;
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
