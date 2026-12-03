use std::time::Duration;

use bollard::models::{ContainerCreateBody, HostConfig};
use bollard::query_parameters::{CreateContainerOptionsBuilder, RemoveContainerOptionsBuilder};
use ferrodock_core::{AppError, AppResult, Id};
use futures_util::StreamExt;
use tokio_util::sync::CancellationToken;

use super::attended::{AttendedCommand, AttendedEnd};
use super::exec::{ShellSession, ShellSize};
use super::helper::helper_labels;
use super::{DockerEngine, docker_error};
use crate::deploy_log::DeployLog;
use crate::ssh::quote;

pub(super) const HELPER_IMAGE: &str = "busybox:1.37";
const HELPER_PREFIX: &str = "ferrodock-host";
const HELPER_LIFETIME: &str = "90000";
const ENTER_HOST: &[&str] = &[
    "nsenter", "-t", "1", "-m", "-u", "-i", "-n", "-p", "--", "/bin/sh", "-c",
];
const LOGIN_SHELL: &str = "cd /root 2>/dev/null; export HOME=/root USER=root LOGNAME=root; \
    command -v bash >/dev/null 2>&1 && exec bash -l; exec sh -l";
const SCRIPT_TIMEOUT: Duration = Duration::from_mins(2);

pub struct HostHelper {
    docker: DockerEngine,
    id: String,
}

impl std::fmt::Debug for HostHelper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("HostHelper").field(&self.id).finish()
    }
}

impl Drop for HostHelper {
    fn drop(&mut self) {
        let (docker, id) = (self.docker.clone(), std::mem::take(&mut self.id));
        tokio::spawn(async move {
            let remove = RemoveContainerOptionsBuilder::new().force(true).build();
            let _ = docker.client.remove_container(&id, Some(remove)).await;
        });
    }
}

fn entered(script: &str) -> Vec<String> {
    ENTER_HOST
        .iter()
        .copied()
        .chain([script])
        .map(str::to_owned)
        .collect()
}

fn entered_line(script: &str) -> String {
    let words: Vec<String> = entered(script).iter().map(|word| quote(word)).collect();
    words.join(" ")
}

fn helper_body() -> ContainerCreateBody {
    ContainerCreateBody {
        image: Some(HELPER_IMAGE.to_owned()),
        entrypoint: Some(vec!["sleep".to_owned(), HELPER_LIFETIME.to_owned()]),
        cmd: Some(Vec::new()),
        labels: Some(helper_labels()),
        host_config: Some(HostConfig {
            privileged: Some(true),
            pid_mode: Some("host".to_owned()),
            network_mode: Some("none".to_owned()),
            auto_remove: Some(true),
            ..HostConfig::default()
        }),
        ..ContainerCreateBody::default()
    }
}

impl DockerEngine {
    async fn open_host(&self) -> AppResult<HostHelper> {
        self.ensure_image(HELPER_IMAGE).await?;
        let name = format!("{HELPER_PREFIX}-{}", Id::new().as_uuid().simple());
        let options = CreateContainerOptionsBuilder::new().name(&name).build();
        let created = self
            .client
            .create_container(Some(options), helper_body())
            .await
            .map_err(docker_error)?;
        let helper = HostHelper {
            docker: self.clone(),
            id: created.id,
        };
        self.start_workload(&helper.id).await?;
        Ok(helper)
    }

    pub async fn open_host_shell(&self, size: ShellSize) -> AppResult<(ShellSession, HostHelper)> {
        let helper = self.open_host().await?;
        let session = self
            .open_terminal(&helper.id, size, entered(LOGIN_SHELL))
            .await?;
        Ok((session, helper))
    }

    pub async fn run_on_host(&self, script: &str) -> AppResult<String> {
        let helper = self.open_host().await?;
        let mut pipe = self
            .open_pipe(&helper.id, &entered_line(script), false)
            .await?;
        let mut output = Vec::new();
        let reading = async {
            while let Some(chunk) = pipe.stdout.next().await {
                output.extend_from_slice(&chunk?);
            }
            Ok::<(), AppError>(())
        };
        tokio::time::timeout(SCRIPT_TIMEOUT, reading)
            .await
            .map_err(|_| AppError::validation("SERVER_AUDIT_FAILED"))??;
        self.close_pipe(&pipe.done, "SERVER_AUDIT_FAILED").await?;
        Ok(String::from_utf8_lossy(&output).into_owned())
    }

    pub async fn run_attended_on_host(
        &self,
        command: AttendedCommand<'_>,
        log: &DeployLog,
        cancel: &CancellationToken,
    ) -> AppResult<AttendedEnd> {
        let helper = self.open_host().await?;
        let inside = AttendedCommand {
            container: &helper.id,
            script: &entered_line(command.script),
            ..command
        };
        self.run_attended(inside, log, cancel).await
    }
}
