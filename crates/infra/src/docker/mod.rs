pub(crate) mod attended;
mod build;
mod cleanup;
mod compose_commands;
mod compose_copy;
mod compose_override;
mod compose_place;
mod compose_policy;
mod compose_runner;
mod compose_stack;
mod containers;
mod database;
mod databases;
mod events;
mod exec;
mod exec_pipe;
mod health;
mod helper;
mod host_access;
mod image;
mod images;
mod isolation;
mod log_limits;
mod logs;
mod maintenance;
mod naming;
mod port_probe;
mod prune;
mod readiness;
mod registry_check;
mod registry_logins;
mod restarts;
mod reuse;
mod run_output;
mod service_states;
mod stats;
mod task;
mod updater;
mod workload_options;
mod workload_storage;
mod workloads;

use std::path::Path;

use bollard::{API_DEFAULT_VERSION, Docker};
use ferrodock_core::{AppError, AppResult, ErrorKind};
use serde::Serialize;
use tokio::process::Command;

use crate::process::isolated;

pub use attended::{AttendedCommand, AttendedEnd, run_marker};
pub use build::{BuildOutput, ImageBuild, build_image, label_image, secret_variable};
pub use compose_commands::{compose_down, compose_preview, compose_service_up};
pub use compose_copy::remove_stack_files;
pub use compose_override::OVERRIDE_FILE;
pub use compose_place::staging_directory;
pub use compose_policy::audit_compose;
pub use compose_runner::{COMPOSE_IMAGE, ComposeRun};
pub use compose_stack::{ComposeTarget, ComposeUp, STACK_FILE, StackContents, compose_up};
pub use containers::{ContainerAction, ContainerInfo};
pub use database::DatabaseTarget;
pub use databases::{DATABASE_LABEL, DatabaseContainer, DatabaseSpec};
pub use events::{ContainerEvent, EventStream};
pub use exec::{ShellInput, ShellOutput, ShellSession, ShellSize, ShellTarget};
pub use exec_pipe::{ExecPipe, PipeDone, PipeOutput};
pub use health::{HealthProbe, WorkloadHealth};
pub use helper::VolumeTask;
pub use host_access::HostHelper;
pub use image::validate_image;
pub use images::WORKLOAD_NETWORK;
pub use logs::{LogLine, LogQuery, LogStream};
pub use maintenance::{MAINTENANCE_HOST, MAINTENANCE_PORT};
pub use naming::{
    application_key, application_volume, compose_directory, compose_project, compose_service_alias,
    network_alias, short_key,
};
pub use registry_logins::{RegistryLogin, RegistryLogins, registry_host};
pub use restarts::RestartState;
pub use reuse::BuildIdentity;
pub use service_states::{ContainerPhase, ServiceContainer};
pub use stats::ContainerStats;
pub use updater::{UPDATER_NAME, UpdaterSpec};
pub use workload_options::{WorkloadFile, WorkloadOptions};
pub use workload_storage::{MountSource, WorkloadMount, WorkloadPort};
pub use workloads::{
    APPLICATION_LABEL, DEPLOYMENT_LABEL, MAX_STOP_GRACE_SECONDS, WorkloadContainer, WorkloadSpec,
};

const SOCKET_TIMEOUT: u64 = 120;
const MAX_REFERENCE_LEN: usize = 128;
pub const MANAGED_LABEL: &str = "ferrodock.managed";
pub const CONTROL_PLANE_PROJECT: &str = "ferrodock";
const COMPOSE_PROJECT_LABEL: &str = "com.docker.compose.project";

#[derive(Debug, Clone)]
pub struct DockerEngine {
    client: Docker,
    cli_host: Option<String>,
    logins: RegistryLogins,
}

#[derive(Debug, Clone, Serialize)]
pub struct EngineInfo {
    pub version: String,
    pub api_version: String,
    pub os: String,
    pub arch: String,
}

impl DockerEngine {
    pub fn connect_local() -> AppResult<Self> {
        let client = Docker::connect_with_local_defaults().map_err(docker_error)?;
        Ok(Self {
            client,
            cli_host: None,
            logins: RegistryLogins::default(),
        })
    }

    pub(crate) fn at_socket(path: &Path) -> AppResult<Self> {
        let address = path.to_string_lossy().into_owned();
        let client = Docker::connect_with_local(&address, SOCKET_TIMEOUT, API_DEFAULT_VERSION)
            .map_err(docker_error)?;
        let cli_host = if cfg!(windows) {
            format!("npipe://{}", address.replace('\\', "/"))
        } else {
            format!("unix://{address}")
        };
        Ok(Self {
            client,
            cli_host: Some(cli_host),
            logins: RegistryLogins::default(),
        })
    }

    pub(crate) async fn negotiated(&self) -> AppResult<Self> {
        let client = self.client.clone().negotiate_version().await;
        Ok(Self {
            client: client.map_err(docker_error)?,
            cli_host: self.cli_host.clone(),
            logins: self.logins.clone(),
        })
    }

    fn runs_beside_panel(&self) -> bool {
        self.cli_host.is_none()
    }

    fn cli(&self) -> Command {
        let mut command = isolated("docker");
        command
            .env("DOCKER_BUILDKIT", "1")
            .env("BUILDKIT_PROGRESS", "plain");
        if let Some(host) = &self.cli_host {
            command.env("DOCKER_HOST", host);
        }
        if let Some(config) = self.logins.config() {
            command.env("DOCKER_AUTH_CONFIG", config.as_str());
        }
        command
    }

    pub async fn info(&self) -> AppResult<EngineInfo> {
        let version = self.client.version().await.map_err(docker_error)?;
        Ok(EngineInfo {
            version: version.version.unwrap_or_default(),
            api_version: version.api_version.unwrap_or_default(),
            os: version.os.unwrap_or_default(),
            arch: version.arch.unwrap_or_default(),
        })
    }
}

pub(crate) fn docker_error(error: bollard::errors::Error) -> AppError {
    match &error {
        bollard::errors::Error::DockerResponseServerError {
            status_code: 404, ..
        } => AppError::not_found("CONTAINER_NOT_FOUND").with_source(error),
        bollard::errors::Error::DockerResponseServerError {
            status_code: 409, ..
        } => AppError::conflict("CONTAINER_STATE_CONFLICT").with_source(error),
        _ => AppError::new(ErrorKind::Unavailable, "DOCKER_UNAVAILABLE").with_source(error),
    }
}

pub(crate) fn is_not_modified(error: &bollard::errors::Error) -> bool {
    matches!(
        error,
        bollard::errors::Error::DockerResponseServerError {
            status_code: 304,
            ..
        }
    )
}

pub fn validate_reference(reference: &str) -> AppResult<&str> {
    let valid = !reference.is_empty()
        && reference.len() <= MAX_REFERENCE_LEN
        && reference.starts_with(|c: char| c.is_ascii_alphanumeric())
        && reference
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'));
    if valid {
        Ok(reference)
    } else {
        Err(AppError::validation("CONTAINER_REFERENCE_INVALID"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_ids_and_names_only() {
        assert!(validate_reference("3f2a9c1b7d4e").is_ok());
        assert!(validate_reference("ferrodock-postgres-1").is_ok());
        assert!(validate_reference("../containers").is_err());
        assert!(validate_reference("name/with/slash").is_err());
        assert!(validate_reference("-leading-dash").is_err());
        assert!(validate_reference("").is_err());
        assert!(validate_reference(&"a".repeat(129)).is_err());
    }
}
