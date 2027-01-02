use std::path::Path;

use ferrodock_core::{AppError, AppResult, Id};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

use super::DockerEngine;
use super::compose_commands::{compose_run, start_actions};
use super::compose_copy::remove_stack_files;
use super::compose_override::{Attachment, OVERRIDE_FILE, Overlay, render_override};
use super::compose_place::{
    Placement, mounted_paths, previous_directory, reads_placed_files, staging_directory,
    write_manifest,
};
use super::compose_policy::audit_compose;
use super::compose_runner::ComposeRun;
use crate::deploy_log::DeployLog;
use crate::process::ensure_wanted;
use crate::ssh::SshHost;

pub const STACK_FILE: &str = "compose.yml";

#[derive(Debug)]
pub struct ComposeUp<'a> {
    pub project: &'a str,
    pub variables: &'a [(String, String)],
    pub file: &'a str,
    pub directory: &'a Path,
    pub application_id: Id,
    pub trusted: bool,
    pub isolated: bool,
    pub one_shot: &'a [String],
    pub contents: StackContents<'a>,
}

#[derive(Debug, Clone, Copy)]
pub enum StackContents<'a> {
    Checkout { release: &'a str },
    Generated { unchanged_root: Option<&'a str> },
}

#[derive(Debug, Clone, Copy)]
pub struct ComposeTarget<'a> {
    pub panel: &'a DockerEngine,
    pub docker: &'a DockerEngine,
    pub ssh: Option<&'a SshHost>,
}

async fn checked_config(
    docker: &DockerEngine,
    compose: &ComposeUp<'_>,
    staged: &Path,
    log: &DeployLog,
) -> AppResult<Value> {
    let inspect = compose_run(
        compose,
        staged,
        &[compose.file],
        &["config", "--format", "json"],
    );
    let rendered = docker.compose_config(&inspect).await?;
    if compose.trusted {
        log.step("Trusted stack: compose security checks skipped")
            .await;
    } else {
        audit_compose(&rendered, staged, compose.project)?;
        log.step("Compose file passed the security checks").await;
    }
    serde_json::from_str(&rendered)
        .map_err(|error| AppError::validation("COMPOSE_CONFIG_INVALID").with_source(error))
}

async fn put_in_place(
    target: ComposeTarget<'_>,
    compose: &ComposeUp<'_>,
    (staged, mounted): (&Path, &[String]),
    log: &DeployLog,
) -> AppResult<()> {
    let placement = Placement {
        directory: compose.directory,
        mounted,
        kept: match compose.contents {
            StackContents::Generated { unchanged_root } => unchanged_root,
            StackContents::Checkout { .. } => None,
        },
        trusted: compose.trusted,
    };
    if let Some(ssh) = target.ssh {
        log.step("Copying the stack to the server").await;
        ssh.remove_path(&staged.to_string_lossy()).await?;
        ssh.mirror_directory(staged).await?;
        target.docker.place_stack(&placement).await?;
    }
    target.panel.place_stack(&placement).await
}

async fn forget_previous(target: ComposeTarget<'_>, directory: &Path) {
    let previous = previous_directory(directory);
    let mut removed = remove_stack_files(target.panel, None, &previous).await;
    if target.ssh.is_some() {
        let remote = remove_stack_files(target.docker, target.ssh, &previous).await;
        removed = removed.and(remote);
    }
    if let Err(error) = removed {
        tracing::warn!(code = error.code(), "previous stack files not removed");
    }
}

fn overlay<'a>(compose: &ComposeUp<'a>, config: &Value, staged: &Path) -> Overlay<'a> {
    let StackContents::Checkout { release } = compose.contents else {
        return Overlay::default();
    };
    let services = config["services"].as_object().into_iter().flatten();
    Overlay {
        release,
        refreshed: services
            .filter(|(_, service)| reads_placed_files(config, service, staged))
            .map(|(name, _)| name.clone())
            .collect(),
        ..Overlay::default()
    }
}

async fn write_override(staged: &Path, document: String) -> AppResult<()> {
    write_manifest(staged).await?;
    tokio::fs::write(staged.join(OVERRIDE_FILE), document)
        .await
        .map_err(AppError::internal)
}

async fn start(
    docker: &DockerEngine,
    compose: &ComposeUp<'_>,
    config: &Value,
    (log, cancel): (&DeployLog, &CancellationToken),
) -> AppResult<()> {
    for action in start_actions(config, compose.one_shot) {
        let action: Vec<&str> = action.iter().map(String::as_str).collect();
        let files = [compose.file, OVERRIDE_FILE];
        let run = ComposeRun {
            deploys: Some(compose.project),
            ..compose_run(compose, compose.directory, &files, &action)
        };
        docker.compose_logged(&run, log, cancel).await?;
    }
    Ok(())
}

pub async fn compose_up(
    target: ComposeTarget<'_>,
    compose: ComposeUp<'_>,
    log: &DeployLog,
    cancel: &CancellationToken,
) -> AppResult<()> {
    let docker = target.docker;
    let staged = staging_directory(compose.directory);
    let config = checked_config(target.panel, &compose, &staged, log).await?;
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
    let overlay = Overlay {
        log_limits: docker.log_limits().await?,
        ..overlay(&compose, &config, &staged)
    };
    let document = render_override(&config, attachment, &overlay)?;
    write_override(&staged, document).await?;
    ensure_wanted(cancel)?;
    let mounted = mounted_paths(&config, &staged);
    put_in_place(target, &compose, (&staged, &mounted), log).await?;
    log.step(&format!("Starting compose project {}", compose.project))
        .await;
    start(docker, &compose, &config, (log, cancel)).await?;
    forget_previous(target, compose.directory).await;
    if !compose.isolated {
        docker
            .close_isolated_network(compose.application_id)
            .await?;
    }
    Ok(())
}
