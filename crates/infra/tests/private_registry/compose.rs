use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_infra::docker::{ComposeRun, DockerEngine};
use tokio_util::sync::CancellationToken;

use crate::registry::PrivateRegistry;
use crate::{code, open_log, signed_in};

#[tokio::test]
async fn compose_pulls_with_the_login_but_cannot_read_it() -> AppResult<()> {
    let registry = PrivateRegistry::start().await?;
    let image = registry.publish("stack")?;
    let directory = tempfile::tempdir().map_err(AppError::internal)?;
    let content = format!(
        "services:\n  app:\n    image: {image}\n    command: ['true']\n    environment:\n      SEEN: 'x$DOCKER_CONFIG$DOCKER_AUTH_CONFIG'\n"
    );
    std::fs::write(directory.path().join("compose.yml"), content).map_err(AppError::internal)?;
    let project = format!("fd-login-{}", Id::new());
    let act = |action: &[&str]| ComposeRun {
        directory: directory.path(),
        arguments: ["-p", &project]
            .iter()
            .chain(action)
            .map(|part| (*part).to_owned())
            .collect(),
        variables: &[],
        deploys: Some(&project),
    };
    let anonymous = DockerEngine::connect_local()?;
    let docker = signed_in(&anonymous, registry.login());
    let (log, cancel) = (open_log().await?, CancellationToken::new());
    let refused = anonymous
        .compose_logged(&act(&["create"]), &log, &cancel)
        .await;
    let created = docker
        .compose_logged(&act(&["create"]), &log, &cancel)
        .await;
    let config = docker.compose_config(&act(&["config"])).await;
    docker
        .compose_logged(&act(&["down", "--rmi", "all"]), &log, &cancel)
        .await?;
    assert_eq!(code(refused), Some("COMPOSE_UP_FAILED"));
    created?;
    assert!(config?.contains("SEEN: x\n"));
    Ok(())
}
