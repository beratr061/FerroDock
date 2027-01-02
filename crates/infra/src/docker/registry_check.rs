use std::process::{Output, Stdio};
use std::time::Duration;

use ferrodock_core::{AppError, AppResult, ErrorKind};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use super::DockerEngine;
use super::registry_logins::{DOCKER_HUB, RegistryLogin};

const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const NO_CREDENTIAL_STORE: &str = r#"{"credHelpers":{"ferrodock.invalid":"none"}}"#;
const REJECTIONS: [&str; 6] = [
    "401",
    "403",
    "unauthorized",
    "forbidden",
    "denied",
    "incorrect username or password",
];

fn unreachable() -> AppError {
    AppError::validation("REGISTRY_UNREACHABLE")
}

fn verdict(output: &Output) -> AppResult<()> {
    if output.status.success() {
        return Ok(());
    }
    let answer = String::from_utf8_lossy(&output.stderr).to_ascii_lowercase();
    if REJECTIONS.iter().any(|sign| answer.contains(sign)) {
        Err(AppError::validation("REGISTRY_LOGIN_REJECTED"))
    } else {
        Err(unreachable())
    }
}

async fn answered(mut command: Command, password: &str) -> AppResult<Output> {
    let no_docker =
        |error| AppError::new(ErrorKind::Unavailable, "DOCKER_UNAVAILABLE").with_source(error);
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(no_docker)?;
    if let Some(mut input) = child.stdin.take() {
        input
            .write_all(password.as_bytes())
            .await
            .map_err(no_docker)?;
    }
    child.wait_with_output().await.map_err(no_docker)
}

impl DockerEngine {
    pub async fn check_login(&self, login: &RegistryLogin) -> AppResult<()> {
        let scratch = tempfile::tempdir().map_err(AppError::internal)?;
        tokio::fs::write(scratch.path().join("config.json"), NO_CREDENTIAL_STORE)
            .await
            .map_err(AppError::internal)?;
        let mut command = self.cli();
        command
            .env("DOCKER_CONFIG", scratch.path())
            .args(["login", "--password-stdin"])
            .arg(format!("--username={}", login.username));
        if login.host != DOCKER_HUB {
            command.arg(&login.host);
        }
        let answer = tokio::time::timeout(CHECK_TIMEOUT, answered(command, &login.password));
        verdict(&answer.await.map_err(|_| unreachable())??)
    }
}
