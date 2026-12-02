use std::collections::HashMap;

use bollard::models::{
    ContainerCreateBody, EndpointSettings, HostConfig, NetworkingConfig, RestartPolicy,
    RestartPolicyNameEnum,
};
use bollard::query_parameters::{
    CreateContainerOptionsBuilder, ListContainersOptionsBuilder, LogsOptionsBuilder,
    RemoveContainerOptionsBuilder,
};
use ferrodock_core::AppResult;
use futures_util::StreamExt;

use super::health::{WorkloadHealth, health_config};
use super::images::WORKLOAD_NETWORK;
use super::workload_options::{WorkloadFile, WorkloadOptions, with_options};
use super::workload_storage::{WorkloadMount, WorkloadPort, exposed_ports, with_storage};
use super::{DockerEngine, MANAGED_LABEL, docker_error, is_not_modified};

pub const APPLICATION_LABEL: &str = "ferrodock.application";
pub const DEPLOYMENT_LABEL: &str = "ferrodock.deployment";
const DIAGNOSTIC_LINES: &str = "40";

#[derive(Debug, Clone)]
pub struct WorkloadSpec {
    pub name: String,
    pub image: String,
    pub application_id: String,
    pub deployment_id: String,
    pub alias: String,
    pub env: Vec<String>,
    pub mounts: Vec<WorkloadMount>,
    pub ports: Vec<WorkloadPort>,
    pub memory_bytes: Option<i64>,
    pub nano_cpus: Option<i64>,
    pub stop_grace_seconds: u16,
    pub health: Option<WorkloadHealth>,
    pub options: WorkloadOptions,
    pub files: Vec<WorkloadFile>,
}

#[derive(Debug, Clone)]
pub struct WorkloadContainer {
    pub id: String,
    pub name: String,
    pub deployment_id: Option<String>,
    pub running: bool,
}

fn labels(spec: &WorkloadSpec) -> HashMap<String, String> {
    HashMap::from([
        (MANAGED_LABEL.to_owned(), "true".to_owned()),
        (APPLICATION_LABEL.to_owned(), spec.application_id.clone()),
        (DEPLOYMENT_LABEL.to_owned(), spec.deployment_id.clone()),
    ])
}

pub(super) fn container_body(spec: &WorkloadSpec) -> ContainerCreateBody {
    let endpoint = EndpointSettings {
        aliases: Some(vec![spec.alias.clone()]),
        ..EndpointSettings::default()
    };
    ContainerCreateBody {
        image: Some(spec.image.clone()),
        env: Some(spec.env.clone()),
        labels: Some(labels(spec)),
        exposed_ports: exposed_ports(&spec.ports),
        healthcheck: spec.health.as_ref().map(health_config),
        stop_timeout: Some(i64::from(spec.stop_grace_seconds)),
        host_config: Some(with_storage(
            with_options(
                HostConfig {
                    restart_policy: Some(RestartPolicy {
                        name: Some(RestartPolicyNameEnum::UNLESS_STOPPED),
                        maximum_retry_count: None,
                    }),
                    network_mode: Some(WORKLOAD_NETWORK.to_owned()),
                    memory: spec.memory_bytes,
                    memory_swap: spec.memory_bytes,
                    nano_cpus: spec.nano_cpus,
                    ..HostConfig::default()
                },
                &spec.options,
            ),
            &spec.mounts,
            &spec.ports,
        )),
        networking_config: Some(NetworkingConfig {
            endpoints_config: Some(HashMap::from([(WORKLOAD_NETWORK.to_owned(), endpoint)])),
        }),
        ..ContainerCreateBody::default()
    }
}

impl DockerEngine {
    pub async fn run_workload(&self, spec: &WorkloadSpec) -> AppResult<String> {
        let options = CreateContainerOptionsBuilder::new()
            .name(&spec.name)
            .build();
        let created = self
            .client
            .create_container(Some(options), container_body(spec))
            .await
            .map_err(docker_error)?;
        if let Err(error) = self.prepare_and_start(&created.id, &spec.files).await {
            let _ = self.remove_workload(&created.id).await;
            return Err(error);
        }
        Ok(created.id)
    }

    pub(super) async fn prepare_and_start(
        &self,
        id: &str,
        files: &[WorkloadFile],
    ) -> AppResult<()> {
        self.write_files(id, files).await?;
        self.start_workload(id).await
    }

    pub async fn start_workload(&self, id: &str) -> AppResult<()> {
        match self.client.start_container(id, None).await {
            Err(error) if !is_not_modified(&error) => Err(docker_error(error)),
            _ => Ok(()),
        }
    }

    pub async fn stop_workload(&self, id: &str) -> AppResult<()> {
        match self.client.stop_container(id, None).await {
            Err(error) if !is_not_modified(&error) => Err(docker_error(error)),
            _ => Ok(()),
        }
    }

    pub async fn remove_workload(&self, id: &str) -> AppResult<()> {
        let options = RemoveContainerOptionsBuilder::new().force(true).build();
        self.client
            .remove_container(id, Some(options))
            .await
            .map_err(docker_error)
    }

    pub async fn application_workloads(
        &self,
        application_id: &str,
    ) -> AppResult<Vec<WorkloadContainer>> {
        let filter = format!("{APPLICATION_LABEL}={application_id}");
        let options = ListContainersOptionsBuilder::new()
            .all(true)
            .filters(&HashMap::from([("label", vec![filter.as_str()])]))
            .build();
        let containers = self
            .client
            .list_containers(Some(options))
            .await
            .map_err(docker_error)?;
        Ok(containers
            .into_iter()
            .map(|summary| WorkloadContainer {
                id: summary.id.unwrap_or_default(),
                name: summary
                    .names
                    .and_then(|names| names.into_iter().next())
                    .map(|name| name.trim_start_matches('/').to_owned())
                    .unwrap_or_default(),
                deployment_id: summary
                    .labels
                    .and_then(|mut labels| labels.remove(DEPLOYMENT_LABEL)),
                running: summary
                    .state
                    .is_some_and(|state| state.to_string() == "running"),
            })
            .collect())
    }

    pub async fn recent_output(&self, id: &str) -> Vec<String> {
        let options = LogsOptionsBuilder::new()
            .stdout(true)
            .stderr(true)
            .tail(DIAGNOSTIC_LINES)
            .build();
        let mut stream = self.client.logs(id, Some(options));
        let mut lines = Vec::new();
        while let Some(Ok(chunk)) = stream.next().await {
            lines.extend(chunk.to_string().lines().map(str::to_owned));
        }
        lines
    }
}
