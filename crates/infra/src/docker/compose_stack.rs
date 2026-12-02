use std::path::Path;

use ferrodock_core::{AppError, AppResult, Id};
use tokio_util::sync::CancellationToken;

use super::DockerEngine;
use super::build::docker;
use super::compose_override::{Attachment, OVERRIDE_FILE, render_override};
use super::compose_policy::audit_compose;
use super::compose_runner::ComposeRun;
use super::naming::compose_project;
use crate::deploy_log::DeployLog;
use crate::process::capture;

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

pub async fn compose_up(
    docker: &DockerEngine,
    compose: ComposeUp<'_>,
    log: &DeployLog,
    cancel: &CancellationToken,
) -> AppResult<()> {
    let rendered = checked_config(docker, &compose, log).await?;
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
    let override_file = compose.directory.join(OVERRIDE_FILE);
    tokio::fs::write(&override_file, document)
        .await
        .map_err(AppError::internal)?;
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

pub async fn compose_down(project: &str, remove_volumes: bool) -> AppResult<()> {
    let mut command = docker();
    command.args(["compose", "-p", project, "down", "--remove-orphans"]);
    if remove_volumes {
        command.arg("--volumes");
    }
    capture(command, "COMPOSE_DOWN_FAILED").await.map(|_| ())
}

pub async fn compose_service_up(file: &Path, directory: &Path, service: &str) -> AppResult<()> {
    let mut command = docker();
    command
        .args(["compose", "-f"])
        .arg(file)
        .arg("--project-directory")
        .arg(directory)
        .args(["up", "-d", "--no-deps", service]);
    capture(command, "COMPOSE_UP_FAILED").await.map(|_| ())
}
