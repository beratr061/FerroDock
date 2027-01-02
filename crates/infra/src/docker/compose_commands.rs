use std::path::Path;

use ferrodock_core::{AppResult, Id};
use serde_json::Value;

use super::DockerEngine;
use super::compose_override::OVERRIDE_FILE;
use super::compose_runner::ComposeRun;
use super::compose_stack::{ComposeUp, StackContents};
use super::naming::compose_project;
use crate::process::capture;

const COMPOSE_WAIT_SECONDS: &str = "300";

pub(super) fn compose_run<'a>(
    compose: &ComposeUp<'a>,
    directory: &'a Path,
    files: &[&str],
    action: &[&str],
) -> ComposeRun<'a> {
    let mut arguments = vec!["-p".to_owned(), compose.project.to_owned()];
    for file in files {
        let file = directory.join(file).to_string_lossy().into_owned();
        arguments.extend(["-f".to_owned(), file]);
    }
    let file = directory.join(compose.file);
    let project_directory = file.parent().unwrap_or(directory);
    arguments.extend([
        "--project-directory".to_owned(),
        project_directory.to_string_lossy().into_owned(),
    ]);
    arguments.extend(action.iter().map(|part| (*part).to_owned()));
    ComposeRun {
        directory,
        arguments,
        variables: compose.variables,
        deploys: None,
    }
}

pub(super) fn start_actions(config: &Value, one_shot: &[String]) -> Vec<Vec<String>> {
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

pub async fn compose_preview(
    docker: &DockerEngine,
    application_id: Id,
    file: &str,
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
        contents: StackContents::Generated {
            unchanged_root: None,
        },
    };
    let action = ["config", "--no-interpolate", "--no-path-resolution"];
    docker
        .compose_config(&compose_run(
            &compose,
            directory,
            &[file, OVERRIDE_FILE],
            &action,
        ))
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
        let config = serde_json::json!({"services":{"--build":{},"migrate":{}}});
        let actions = start_actions(&config, &["migrate".to_owned()]);
        let named: Vec<&[String]> = actions
            .iter()
            .filter_map(|action| action.split(|part| part == "--").nth(1))
            .collect();
        assert_eq!(named, [["--build"], ["migrate"]]);
    }
}
