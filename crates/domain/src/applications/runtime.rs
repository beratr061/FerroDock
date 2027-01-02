use std::path::PathBuf;
use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::{ApplicationRecord, SourceRecord};
use ferrodock_infra::docker::{
    APPLICATION_LABEL, OVERRIDE_FILE, RestartState, STACK_FILE, WorkloadContainer, application_key,
    compose_directory, compose_down, compose_preview, compose_project, remove_stack_files,
};
use ferrodock_infra::git::contained_path;

use tokio::sync::Semaphore;

use super::service::ApplicationService;
use crate::auth::{Principal, Role};
use crate::domains::is_compose;
use crate::servers::{Fleet, Host};

const PARALLEL_SURVEYS: usize = 2;

#[derive(Debug, Clone)]
pub struct Runtime {
    pub fleet: Fleet,
    pub data_dir: PathBuf,
    pub surveys: Arc<Semaphore>,
}

impl Runtime {
    pub fn new(fleet: Fleet, data_dir: PathBuf) -> Self {
        Self {
            fleet,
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
        self.workloads(principal, id)
            .await
            .map(|(_, containers)| containers)
    }

    pub(super) async fn workloads(
        &self,
        principal: &Principal,
        id: Id,
    ) -> AppResult<(Host, Vec<WorkloadContainer>)> {
        let record = self.owned(principal, id).await?;
        let host = self.runtime.fleet.host(record.server_id).await?;
        let containers = host
            .docker
            .application_workloads(&record.id.to_string())
            .await?;
        Ok((host, containers))
    }

    pub async fn container_states(
        &self,
        principal: &Principal,
        id: Id,
    ) -> AppResult<Vec<(WorkloadContainer, RestartState)>> {
        let mut described = Vec::new();
        let (host, containers) = self.workloads(principal, id).await?;
        for container in containers {
            let state = host.docker.restart_state(&container.id).await;
            described.push((container, state));
        }
        Ok(described)
    }
}

impl ApplicationService {
    pub async fn discard(&self, principal: &Principal, id: Id) -> AppResult<()> {
        let record = self.owned(principal, id).await?;
        let host = self.runtime.fleet.host(record.server_id).await?;
        host.proxy.publish(&application_key(id), &[], false).await?;
        self.repo.delete(id).await.map(|_| ())
    }

    pub async fn compose_content(&self, principal: &Principal, id: Id) -> AppResult<String> {
        principal.require(Role::Developer)?;
        match self.owned(principal, id).await?.source {
            SourceRecord::Compose(compose) => Ok(compose.content),
            _ => Err(AppError::not_found("COMPOSE_NOT_STORED")),
        }
    }

    pub async fn compose_preview(&self, principal: &Principal, id: Id) -> AppResult<String> {
        principal.require(Role::Developer)?;
        let record = self.owned(principal, id).await?;
        let not_deployed = || AppError::validation("COMPOSE_NOT_DEPLOYED");
        let file = match &record.source {
            SourceRecord::Git(git) => git.build_path.as_str(),
            SourceRecord::Compose(_) => STACK_FILE,
            SourceRecord::Image(_) => return Err(not_deployed()),
        };
        let directory = compose_directory(&self.runtime.data_dir, id);
        if !is_compose(&record) || !directory.join(OVERRIDE_FILE).exists() {
            return Err(not_deployed());
        }
        contained_path(&directory, file)?;
        compose_preview(&self.runtime.fleet.panel().docker, id, file, &directory).await
    }
}

impl Runtime {
    pub async fn teardown(&self, record: &ApplicationRecord, remove_data: bool) -> AppResult<()> {
        let id = record.id;
        let host = self.fleet.host(record.server_id).await?;
        let docker = &host.docker;
        for container in docker.application_workloads(&id.to_string()).await? {
            docker.remove_workload(&container.id).await?;
        }
        if is_compose(record) {
            self.remove_stack(&host, id, remove_data).await?;
        }
        if remove_data {
            let owner = id.to_string();
            for volume in docker.labelled_volumes((APPLICATION_LABEL, &owner)).await? {
                docker.remove_volume(&volume).await?;
            }
        }
        for image in docker.built_images(&id.to_string()).await? {
            docker.remove_image(&image).await;
        }
        host.proxy.publish(&application_key(id), &[], false).await
    }

    async fn remove_stack(&self, host: &Host, id: Id, remove_data: bool) -> AppResult<()> {
        compose_down(&host.docker, &compose_project(id), remove_data).await?;
        host.docker.close_isolated_network(id).await?;
        let stack = compose_directory(&self.data_dir, id);
        let files = stack.parent().unwrap_or(&stack);
        if host.ssh.is_some() {
            remove_stack_files(&host.docker, host.ssh.as_ref(), files).await?;
        }
        remove_stack_files(&self.fleet.panel().docker, None, files).await
    }
}
