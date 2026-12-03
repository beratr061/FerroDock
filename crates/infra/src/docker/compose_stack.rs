use std::path::{Path, PathBuf};

use ferrodock_core::{AppError, AppResult, Id};
use tokio_util::sync::CancellationToken;

use super::DockerEngine;
use super::compose_copy::remove_stack_files;
use super::compose_override::{Attachment, OVERRIDE_FILE, render_override};
use super::compose_policy::audit_compose;
use super::compose_runner::ComposeRun;
use super::naming::compose_project;
use crate::deploy_log::DeployLog;
use crate::process::capture;
use crate::ssh::SshHost;

const COMPOSE_WAIT_SECONDS: &str = "300";

#[derive(Debug)]
pub struct ComposeUp<'a> {
    pub project: &'a str,
    pub variables: &'a [(String, String)],
    pub file: &'a Path,
    pub directory: &'a Path,
    pub application_id: Id,
    pub trusted: bool,
    pub isolated: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ComposeTarget<'a> {
    pub panel: &'a DockerEngine,
    pub docker: &'a DockerEngine,
    pub ssh: Option<&'a SshHost>,
}

fn compose_run<'a>(
    compose: &ComposeUp<'a>,
    files: &[&Path],
    action: &[&str],
    with_daemon: bool,
) -> ComposeRun<'a> {
    let mut arguments = vec!["-p".to_owned(), compose.project.to_owned()];
    for file in files {
        arguments.extend(["-f".to_owned(), file.to_string_lossy().into_owned()]);
    }
    let project_directory = compose.file.parent().unwrap_or(compose.directory);
    arguments.extend([
        "--project-directory".to_owned(),
        project_directory.to_string_lossy().into_owned(),
    ]);
    arguments.extend(action.iter().map(|part| (*part).to_owned()));
    ComposeRun {
        directory: compose.directory,
        arguments,
        variables: compose.variables,
        with_daemon,
    }
}

async fn checked_config(
    docker: &DockerEngine,
    compose: &ComposeUp<'_>,
    log: &DeployLog,
) -> AppResult<String> {
    let inspect = compose_run(
        compose,
        &[compose.file],
        &["config", "--format", "json"],
        false,
    );
    let rendered = docker.compose_config(&inspect).await?;
    if compose.trusted {
        log.step("Trusted stack: compose security checks skipped")
            .await;
    } else {
        audit_compose(&rendered, compose.directory, compose.project)?;
        log.step("Compose file passed the security checks").await;
    }
    Ok(rendered)
}

async fn place_stack(
    target: ComposeTarget<'_>,
    compose: &ComposeUp<'_>,
    document: String,
    log: &DeployLog,
) -> AppResult<PathBuf> {
    let override_file = compose.directory.join(OVERRIDE_FILE);
    tokio::fs::write(&override_file, document)
        .await
        .map_err(AppError::internal)?;
    if let Some(ssh) = target.ssh {
        log.step("Copying the stack to the server").await;
        remove_stack_files(target.docker, Some(ssh), compose.directory).await?;
        ssh.mirror_directory(compose.directory).await?;
    }
    Ok(override_file)
}

pub async fn compose_up(
    target: ComposeTarget<'_>,
    compose: ComposeUp<'_>,
    log: &DeployLog,
    cancel: &CancellationToken,
) -> AppResult<()> {
    let docker = target.docker;
    let rendered = checked_config(target.panel, &compose, log).await?;
    let isolated_network = if compose.isolated {
        Some(docker.open_isolated_network(compose.application_id).await?)
    } else {
        docker.ensure_network().await?;
        None
    };
    let attachment = Attachment {
        application_id: compose.application_id,
        isolated_network: isolated_network.as_deref(),
    };
    let document = render_override(&rendered, attachment)?;
    let override_file = place_stack(target, &compose, document, log).await?;
    let up = [
        "up",
        "-d",
        "--build",
        "--remove-orphans",
        "--wait",
        "--wait-timeout",
        COMPOSE_WAIT_SECONDS,
    ];
    let run = compose_run(&compose, &[compose.file, &override_file], &up, true);
    log.step(&format!("Starting compose project {}", compose.project))
        .await;
    docker.compose_logged(&run, log, cancel).await?;
    if !compose.isolated {
        docker
            .close_isolated_network(compose.application_id)
            .await?;
    }
    Ok(())
}

pub async fn compose_preview(
    docker: &DockerEngine,
    application_id: Id,
    file: &Path,
    directory: &Path,
) -> AppResult<String> {
    let project = compose_project(application_id);
    let compose = ComposeUp {
        project: &project,
        variables: &[],
        file,
        directory,
        application_id,
        trusted: false,
        isolated: false,
    };
    let files = [file, &directory.join(OVERRIDE_FILE)];
    let action = ["config", "--no-interpolate", "--no-path-resolution"];
    docker
        .compose_config(&compose_run(&compose, &files, &action, false))
        .await
}

pub async fn compose_down(
    docker: &DockerEngine,
    project: &str,
    remove_volumes: bool,
) -> AppResult<()> {
    let mut command = docker.cli();
    command.args(["compose", "-p", project, "down", "--remove-orphans"]);
    if remove_volumes {
        command.arg("--volumes");
    }
    capture(command, "COMPOSE_DOWN_FAILED").await.map(|_| ())
}

pub async fn compose_service_up(
    docker: &DockerEngine,
    file: &Path,
    directory: &Path,
    service: &str,
) -> AppResult<()> {
    let mut command = docker.cli();
    command
        .args(["compose", "-f"])
        .arg(file)
        .arg("--project-directory")
        .arg(directory)
        .args(["up", "-d", "--no-deps", service]);
    capture(command, "COMPOSE_UP_FAILED").await.map(|_| ())
}
