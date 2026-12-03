use std::path::{Path, PathBuf};

use ferrodock_core::{AppError, AppResult, Id};
use serde_json::Value;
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

pub const STACK_FILE: &str = "compose.yml";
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
    pub one_shot: &'a [String],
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

fn start_actions(rendered: &str, one_shot: &[String]) -> Vec<Vec<String>> {
    let up = |flags: &[&str], services: Vec<String>| {
        let flags = ["up", "-d"].iter().chain(flags);
        flags
            .map(|flag| (*flag).to_owned())
            .chain(["--".to_owned()])
            .chain(services)
            .collect()
    };
    let waiting = [
        "--build",
        "--remove-orphans",
        "--wait",
        "--wait-timeout",
        COMPOSE_WAIT_SECONDS,
    ];
    if one_shot.is_empty() {
        return vec![up(&waiting, Vec::new())];
    }
    let config: Value = serde_json::from_str(rendered).unwrap_or_default();
    let lasting: Vec<String> = config["services"]
        .as_object()
        .into_iter()
        .flat_map(|services| services.keys().cloned())
        .filter(|name| !one_shot.contains(name))
        .collect();
    let finishing = up(&[], one_shot.to_vec());
    if lasting.is_empty() {
        vec![finishing]
    } else {
        vec![up(&waiting, lasting), finishing]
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
    log.step(&format!("Starting compose project {}", compose.project))
        .await;
    for action in start_actions(&rendered, compose.one_shot) {
        let action: Vec<&str> = action.iter().map(String::as_str).collect();
        let run = compose_run(&compose, &[compose.file, &override_file], &action, true);
        docker.compose_logged(&run, log, cancel).await?;
    }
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
        one_shot: &[],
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_names_are_never_read_as_flags() {
        let rendered = r#"{"services":{"--build":{},"migrate":{}}}"#;
        let actions = start_actions(rendered, &["migrate".to_owned()]);
        let named: Vec<&[String]> = actions
            .iter()
            .filter_map(|action| action.split(|part| part == "--").nth(1))
            .collect();
        assert_eq!(named, [["--build"], ["migrate"]]);
    }
}
