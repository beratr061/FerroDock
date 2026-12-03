use std::process::Command;

use ferrodock_core::{AppResult, Id};
use ferrodock_infra::deploy_log::DeployLogs;
use ferrodock_infra::docker::DockerEngine;
use tokio_util::sync::CancellationToken;

const SOURCE: &str = "alpine:3.22";
const LOCAL: &str = "registry.invalid/ferrodock-test-kept:1";
const MISSING: &str = "registry.invalid/ferrodock-test-missing:1";

#[tokio::test]
async fn a_failed_pull_keeps_the_local_copy_and_logs_the_reason() -> AppResult<()> {
    let docker = DockerEngine::connect_local()?;
    docker.ensure_image(SOURCE).await?;
    let tagged = Command::new("docker").args(["tag", SOURCE, LOCAL]).status();
    assert!(tagged.is_ok_and(|status| status.success()));
    let logs = DeployLogs::new(std::env::temp_dir().join(format!("fd-pulls-{}", Id::new())));
    let id = Id::new();
    let log = logs.open(id).await?;
    let cancel = CancellationToken::new();
    let kept = docker.pull_or_keep_image(LOCAL, &log, &cancel).await;
    let missing = docker.pull_or_keep_image(MISSING, &log, &cancel).await;
    docker.remove_image(LOCAL).await;
    log.flush().await;
    let text = logs.read(id, 0).await?.text;
    assert!(kept.is_ok());
    assert_eq!(
        missing.err().map(|error| error.code()),
        Some("IMAGE_PULL_FAILED")
    );
    assert!(text.contains("registry.invalid"));
    assert_eq!(text.matches("Using the copy").count(), 1);
    Ok(())
}
