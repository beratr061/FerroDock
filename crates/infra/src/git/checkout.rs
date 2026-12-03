use std::path::{Path, PathBuf};

use ferrodock_core::{AppError, AppResult};
use tokio_util::sync::CancellationToken;

use super::access::{Authorized, GitAccess, git};
use super::source::validate_branch;
use crate::deploy_log::DeployLog;
use crate::process::{capture, run_logged};

#[derive(Debug)]
pub struct CheckoutSpec<'a> {
    pub access: GitAccess<'a>,
    pub branch: &'a str,
    pub destination: &'a Path,
    pub submodules: bool,
}

pub async fn remove_checkout(directory: &Path) -> AppResult<()> {
    if tokio::fs::try_exists(directory).await.unwrap_or(false) {
        tokio::fs::remove_dir_all(directory)
            .await
            .map_err(AppError::internal)?;
    }
    Ok(())
}

pub(super) async fn reset_destination(destination: &Path) -> AppResult<()> {
    remove_checkout(destination).await?;
    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(AppError::internal)?;
    }
    Ok(())
}

pub async fn checkout(
    spec: CheckoutSpec<'_>,
    log: &DeployLog,
    cancel: &CancellationToken,
) -> AppResult<String> {
    validate_branch(spec.branch)?;
    let authorized = Authorized::new(spec.access).await?;
    reset_destination(spec.destination).await?;
    let url = spec.access.url;
    let mut command = authorized.command()?;
    command.args(["clone", "--depth", "1", "--single-branch"]);
    if spec.submodules {
        command.args(["--recurse-submodules", "--shallow-submodules"]);
    } else {
        command.arg("--no-recurse-submodules");
    }
    command
        .args(["--branch", spec.branch, "--", url])
        .arg(spec.destination);
    log.step(&format!("Cloning {url} ({})", spec.branch)).await;
    run_logged(command, log, cancel, "GIT_CLONE_FAILED").await?;
    drop(authorized);
    let mut head = git();
    head.arg("-C")
        .arg(spec.destination)
        .args(["rev-parse", "HEAD"]);
    capture(head, "GIT_CLONE_FAILED").await
}

pub fn contained_path(root: &Path, relative: &str) -> AppResult<PathBuf> {
    let escape = || AppError::validation("BUILD_PATH_INVALID").with_param("path", relative);
    let canonical_root = root.canonicalize().map_err(|_| escape())?;
    let joined = root.join(relative);
    let resolved = joined.canonicalize().map_err(|_| escape())?;
    if resolved.starts_with(&canonical_root) {
        Ok(joined)
    } else {
        Err(escape())
    }
}
