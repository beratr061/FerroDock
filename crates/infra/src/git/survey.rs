use std::path::Path;
use std::time::Duration;

use ferrodock_core::{AppError, AppResult, ErrorKind};

use super::access::{Authorized, GitAccess, git};
use super::checkout::reset_destination;
use super::source::validate_branch;
use crate::process::capture;

const SURVEY_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_FILE_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Default)]
pub struct Survey {
    pub files: Vec<String>,
    pub contents: Vec<(String, String)>,
}

async fn list_files(directory: &Path) -> AppResult<Vec<String>> {
    let mut command = git();
    command
        .arg("-C")
        .arg(directory)
        .args(["ls-tree", "-r", "-z", "--name-only", "HEAD"]);
    let listing = capture(command, "GIT_CLONE_FAILED").await?;
    Ok(listing
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect())
}

async fn cat_file(
    authorized: &Authorized<'_>,
    directory: &Path,
    mode: &str,
    path: &str,
) -> AppResult<String> {
    let mut command = authorized.command()?;
    command
        .arg("-C")
        .arg(directory)
        .args(["cat-file", mode, &format!("HEAD:{path}")]);
    capture(command, "GIT_CLONE_FAILED").await
}

async fn read_small_file(
    authorized: &Authorized<'_>,
    directory: &Path,
    path: &str,
) -> AppResult<Option<String>> {
    let size = cat_file(authorized, directory, "-s", path).await?;
    if size.parse::<u64>().is_ok_and(|size| size <= MAX_FILE_BYTES) {
        let content = cat_file(authorized, directory, "blob", path).await?;
        return Ok(Some(content));
    }
    Ok(None)
}

async fn survey(
    access: GitAccess<'_>,
    branch: &str,
    directory: &Path,
    wanted: impl Fn(&[String]) -> Vec<String>,
) -> AppResult<Survey> {
    let authorized = Authorized::new(access).await?;
    reset_destination(directory).await?;
    let mut clone = authorized.command()?;
    clone
        .args(["clone", "--quiet", "--depth", "1", "--single-branch"])
        .args(["--no-checkout", "--filter=blob:none"])
        .args(["--branch", branch, "--", access.url])
        .arg(directory);
    capture(clone, "GIT_CLONE_FAILED").await?;
    let files = list_files(directory).await?;
    let mut contents = Vec::new();
    for path in wanted(&files) {
        if let Some(content) = read_small_file(&authorized, directory, &path).await? {
            contents.push((path, content));
        }
    }
    Ok(Survey { files, contents })
}

pub async fn survey_repository(
    access: GitAccess<'_>,
    branch: &str,
    directory: &Path,
    wanted: impl Fn(&[String]) -> Vec<String>,
) -> AppResult<Survey> {
    validate_branch(branch)?;
    let work = survey(access, branch, directory, wanted);
    let outcome = tokio::time::timeout(SURVEY_TIMEOUT, work).await;
    let _ = tokio::fs::remove_dir_all(directory).await;
    outcome.map_err(|_| AppError::new(ErrorKind::Unavailable, "GIT_SURVEY_TIMEOUT"))?
}
