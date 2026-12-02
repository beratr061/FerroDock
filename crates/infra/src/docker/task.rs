use std::collections::HashMap;
use std::time::Duration;

use bollard::models::{ContainerCreateBody, HostConfig, RestartPolicy, RestartPolicyNameEnum};
use bollard::query_parameters::{CreateContainerOptionsBuilder, ListContainersOptionsBuilder};
use ferrodock_core::{AppError, AppResult};
use futures_util::StreamExt;
use tokio_util::sync::CancellationToken;

use super::workload_options::WorkloadFile;
use super::workloads::{WorkloadSpec, container_body};
use super::{DockerEngine, MANAGED_LABEL, docker_error};
use crate::deploy_log::DeployLog;
use crate::process::cancelled;

const RELEASE_LABEL: &str = "ferrodock.release";

fn shell(script: &str) -> Vec<String> {
    vec!["sh".to_owned(), "-c".to_owned(), script.to_owned()]
}

fn release_body(spec: &WorkloadSpec, script: &str) -> ContainerCreateBody {
    let body = container_body(spec);
    let never = RestartPolicy {
        name: Some(RestartPolicyNameEnum::NO),
        maximum_retry_count: None,
    };
    ContainerCreateBody {
        entrypoint: Some(shell(script)),
        cmd: Some(Vec::new()),
        healthcheck: None,
        exposed_ports: None,
        networking_config: None,
        labels: Some(HashMap::from([
            (MANAGED_LABEL.to_owned(), "true".to_owned()),
            (RELEASE_LABEL.to_owned(), spec.application_id.clone()),
        ])),
        host_config: body.host_config.map(|host| HostConfig {
            port_bindings: None,
            restart_policy: Some(never),
            ..host
        }),
        ..body
    }
}

impl DockerEngine {
    pub async fn run_release_task(
        &self,
        spec: &WorkloadSpec,
        script: &str,
        log: &DeployLog,
        cancel: &CancellationToken,
    ) -> AppResult<()> {
        self.remove_release_leftovers(&spec.application_id).await?;
        let name = format!("{}-release", spec.name);
        let body = release_body(spec, script);
        let options = CreateContainerOptionsBuilder::new().name(&name).build();
        let created = self
            .client
            .create_container(Some(options), body)
            .await
            .map_err(docker_error)?;
        let outcome = self
            .follow_task(&created.id, &spec.files, log, cancel)
            .await;
        let _ = self.remove_workload(&created.id).await;
        match outcome? {
            0 => Ok(()),
            code => {
                Err(AppError::validation("PRE_DEPLOY_COMMAND_FAILED").with_param("exit_code", code))
            }
        }
    }

    async fn remove_release_leftovers(&self, application_id: &str) -> AppResult<()> {
        let filter = format!("{RELEASE_LABEL}={application_id}");
        let options = ListContainersOptionsBuilder::new()
            .all(true)
            .filters(&HashMap::from([("label", vec![filter.as_str()])]))
            .build();
        let leftovers = self
            .client
            .list_containers(Some(options))
            .await
            .map_err(docker_error)?;
        for id in leftovers.into_iter().filter_map(|container| container.id) {
            self.remove_workload(&id).await?;
        }
        Ok(())
    }

    async fn follow_task(
        &self,
        id: &str,
        files: &[WorkloadFile],
        log: &DeployLog,
        cancel: &CancellationToken,
    ) -> AppResult<i64> {
        self.prepare_and_start(id, files).await?;
        self.follow_output(id, Some(log), cancel).await?;
        Ok(self.exit_code(id).await)
    }

    pub async fn run_in_workload(
        &self,
        container: &str,
        script: &str,
        log: &DeployLog,
        limits: (Duration, &CancellationToken),
    ) -> AppResult<()> {
        const FAILED: &str = "POST_DEPLOY_COMMAND_FAILED";
        let (timeout, cancel) = limits;
        let merged = format!("exec 2>&1\n{script}");
        let work = async {
            let mut pipe = self.open_pipe(container, &merged, false).await?;
            while let Some(chunk) = pipe.stdout.next().await {
                for line in String::from_utf8_lossy(&chunk?).lines() {
                    log.line(line).await;
                }
            }
            self.close_pipe(&pipe.done, FAILED).await
        };
        tokio::select! {
            () = cancel.cancelled() => Err(cancelled()),
            result = tokio::time::timeout(timeout, work) => {
                result.unwrap_or_else(|_| Err(AppError::validation("POST_DEPLOY_COMMAND_TIMEOUT")))
            }
        }
    }
}
