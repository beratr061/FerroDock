use std::path::Path;

use ferrodock_core::{AppError, AppResult};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

use crate::deploy_log::DeployLog;
use crate::process::{capture, isolated, run_logged};

#[derive(Debug)]
pub enum BuildOutput<'a> {
    Image {
        tag: &'a str,
        labels: &'a [(&'a str, &'a str)],
    },
    Directory(&'a Path),
}

#[derive(Debug)]
pub struct ImageBuild<'a> {
    pub dockerfile: &'a Path,
    pub context: &'a Path,
    pub output: BuildOutput<'a>,
    pub target: Option<&'a str>,
    pub arguments: &'a [(String, String)],
    pub secrets: &'a [(String, String)],
    pub fresh: bool,
}

pub fn secret_variable(index: usize) -> String {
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

pub(super) fn docker() -> Command {
    let mut command = isolated("docker");
    command
        .env("DOCKER_BUILDKIT", "1")
        .env("BUILDKIT_PROGRESS", "plain");
    command
}

fn with_labels(command: &mut Command, labels: &[(&str, &str)]) {
    for (key, value) in labels {
        command.arg("--label").arg(format!("{key}={value}"));
    }
}

fn with_output(command: &mut Command, output: &BuildOutput<'_>) {
    match output {
        BuildOutput::Image { tag, labels } => {
            command.args(["-t", tag]);
            with_labels(command, labels);
        }
        BuildOutput::Directory(path) => {
            command
                .arg("--output")
                .arg(format!("type=local,dest={}", path.to_string_lossy()));
        }
    }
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
    with_output(&mut command, &build.output);
    if let Some(target) = build.target {
        command.args(["--target", target]);
    }
    if build.fresh {
        command.arg("--no-cache");
    }
    with_build_values(&mut command, &build);
    command.arg(build.context);
    if let BuildOutput::Image { tag, .. } = build.output {
        log.step(&format!("Building image {tag}")).await;
    }
    run_logged(command, log, cancel, "IMAGE_BUILD_FAILED").await
}

pub async fn label_image(tag: &str, labels: &[(&str, &str)], scratch: &Path) -> AppResult<()> {
    let dockerfile = scratch.join("labels.Dockerfile");
    tokio::fs::write(
        &dockerfile,
        format!(
            "FROM {tag}
"
        ),
    )
    .await
    .map_err(AppError::internal)?;
    let mut command = docker();
    command
        .args(["build", "-q", "-t", tag, "-f"])
        .arg(dockerfile);
    with_labels(&mut command, labels);
    command.arg(scratch);
    capture(command, "IMAGE_BUILD_FAILED").await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_secrets_never_reach_the_command_line() {
        let build = ImageBuild {
            dockerfile: Path::new("Dockerfile"),
            context: Path::new("."),
            output: BuildOutput::Directory(Path::new("out")),
            target: None,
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
