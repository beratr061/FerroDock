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
    pub is_tag: bool,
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
    if spec.is_tag && !is_detached(spec.destination).await? {
        return Err(AppError::validation("GIT_TAG_AMBIGUOUS"));
    }
    head_of(spec.destination, &["rev-parse", "HEAD"]).await
}

async fn head_of(repository: &Path, arguments: &[&str]) -> AppResult<String> {
    let mut head = git();
    head.arg("-C").arg(repository).args(arguments);
    capture(head, "GIT_CLONE_FAILED").await
}

async fn is_detached(repository: &Path) -> AppResult<bool> {
    let name = head_of(repository, &["rev-parse", "--abbrev-ref", "HEAD"]).await?;
    Ok(name == "HEAD")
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

#[cfg(test)]
mod tests {
    use ferrodock_core::Id;

    use super::*;

    const AUTHOR: [&str; 4] = ["-c", "user.name=t", "-c", "user.email=t@example.com"];

    #[tokio::test]
    async fn a_branch_is_told_apart_from_a_tag_checkout() -> AppResult<()> {
        let repository = std::env::temp_dir().join(format!("fd-head-{}", Id::new()));
        std::fs::create_dir_all(&repository).map_err(AppError::internal)?;
        head_of(&repository, &["init", "-q", "-b", "v1"]).await?;
        let commit = ["commit", "-q", "--allow-empty", "-m", "first"];
        head_of(&repository, &[&AUTHOR[..], &commit[..]].concat()).await?;
        assert!(!is_detached(&repository).await?);
        head_of(&repository, &["checkout", "-q", "--detach"]).await?;
        assert!(is_detached(&repository).await?);
        remove_checkout(&repository).await
    }
}
