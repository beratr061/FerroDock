use std::path::Path;

use ferrodock_core::{AppError, AppResult, Id};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

use super::DockerEngine;
use super::compose_override::{OVERRIDE_FILE, render_override};
use super::compose_policy::audit_compose;
use super::compose_runner::ComposeRun;
use crate::deploy_log::DeployLog;
use crate::process::{capture, isolated, run_logged};

const COMPOSE_WAIT_SECONDS: &str = "300";

#[derive(Debug)]
pub struct ImageBuild<'a> {
    pub dockerfile: &'a Path,
    pub context: &'a Path,
    pub tag: &'a str,
    pub labels: &'a [(&'a str, &'a str)],
    pub arguments: &'a [(String, String)],
    pub secrets: &'a [(String, String)],
    pub fresh: bool,
}

fn secret_variable(index: usize) -> String {
    format!("FD_BUILD_SECRET_{index}")
}

fn with_build_values(command: &mut Command, build: &ImageBuild<'_>) {
    for (key, value) in build.arguments {
        command.arg("--build-arg").arg(format!("{key}={value}"));
    }
    for (index, (key, value)) in build.secrets.iter().enumerate() {
        let variable = secret_variable(index);
        command
            .arg("--secret")
            .arg(format!("id={key},env={variable}"))
            .env(variable, value);
    }
}

#[derive(Debug)]
pub struct ComposeUp<'a> {
    pub project: &'a str,
    pub variables: &'a [(String, String)],
    pub file: &'a Path,
    pub directory: &'a Path,
    pub application_id: Id,
    pub trusted: bool,
}

fn docker() -> Command {
    let mut command = isolated("docker");
    command
        .env("DOCKER_BUILDKIT", "1")
        .env("BUILDKIT_PROGRESS", "plain");
    command
}

pub async fn build_image(
    build: ImageBuild<'_>,
    log: &DeployLog,
    cancel: &CancellationToken,
) -> AppResult<()> {
    let mut command = docker();
    command
        .args(["build", "--progress=plain", "--pull", "-f"])
        .arg(build.dockerfile);
    command.args(["-t", build.tag]);
    for (key, value) in build.labels {
        command.arg("--label").arg(format!("{key}={value}"));
    }
    if build.fresh {
        command.arg("--no-cache");
    }
    with_build_values(&mut command, &build);
    command.arg(build.context);
    log.step(&format!("Building image {}", build.tag)).await;
    run_logged(command, log, cancel, "IMAGE_BUILD_FAILED").await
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
        audit_compose(&rendered, compose.directory)?;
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
    let document = render_override(&rendered, compose.application_id)?;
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
    docker.compose_logged(&run, log, cancel).await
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_secrets_never_reach_the_command_line() {
        let build = ImageBuild {
            dockerfile: Path::new("Dockerfile"),
            context: Path::new("."),
            tag: "fd/app:1",
            labels: &[],
            arguments: &[("MODE".to_owned(), "prod".to_owned())],
            secrets: &[("DOCKER_CONFIG".to_owned(), "t0ken".to_owned())],
            fresh: false,
        };
        let mut command = Command::new("docker");
        with_build_values(&mut command, &build);
        let std = command.as_std();
        let args: Vec<_> = std.get_args().map(|arg| arg.to_string_lossy()).collect();
        assert!(args.iter().any(|arg| arg == "MODE=prod"));
        assert!(
            args.iter()
                .any(|arg| arg == "id=DOCKER_CONFIG,env=FD_BUILD_SECRET_0")
        );
        assert!(args.iter().all(|arg| !arg.contains("t0ken")));
        assert!(std.get_envs().all(|(name, _)| name != "DOCKER_CONFIG"));
    }
}
