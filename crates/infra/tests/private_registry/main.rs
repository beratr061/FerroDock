#[cfg(unix)]
mod compose;
mod registry;

use std::path::Path;

use ferrodock_core::{AppResult, Id};
use ferrodock_infra::deploy_log::{DeployLog, DeployLogs};
use ferrodock_infra::docker::{
    BuildOutput, DockerEngine, ImageBuild, RegistryLogin, RegistryLogins, build_image,
};
use registry::{PrivateRegistry, login};
use tokio_util::sync::CancellationToken;

async fn open_log() -> AppResult<DeployLog> {
    let logs = DeployLogs::new(std::env::temp_dir().join(format!("fd-registry-{}", Id::new())));
    logs.open(Id::new()).await
}

fn code<T>(result: AppResult<T>) -> Option<&'static str> {
    result.err().map(|error| error.code())
}

async fn build_from(docker: &DockerEngine, directory: &Path, log: &DeployLog) -> AppResult<()> {
    let build = ImageBuild {
        dockerfile: &directory.join("Dockerfile"),
        context: directory,
        output: BuildOutput::Directory(&directory.join("out")),
        target: None,
        arguments: &[],
        secrets: &[],
        fresh: true,
    };
    build_image(docker, build, log, &CancellationToken::new()).await
}

#[tokio::test]
async fn logins_are_checked_before_they_are_trusted() -> AppResult<()> {
    let docker = DockerEngine::connect_local()?;
    let registry = PrivateRegistry::start().await?;
    assert_eq!(code(docker.check_login(&registry.login()).await), None);
    let wrong = login(&registry.host, "not-the-password");
    assert_eq!(
        code(docker.check_login(&wrong).await),
        Some("REGISTRY_LOGIN_REJECTED")
    );
    let nowhere = login("127.0.0.1:1", "any");
    assert_eq!(
        code(docker.check_login(&nowhere).await),
        Some("REGISTRY_UNREACHABLE")
    );
    Ok(())
}

#[tokio::test]
async fn private_images_are_pulled_and_built_on_only_with_the_login() -> AppResult<()> {
    let registry = PrivateRegistry::start().await?;
    let image = registry.publish("pulled")?;
    let anonymous = DockerEngine::connect_local()?;
    let signed_in = signed_in(&anonymous, registry.login());
    let (log, cancel) = (open_log().await?, CancellationToken::new());
    assert_eq!(
        code(anonymous.pull_image(&image, &log, &cancel).await),
        Some("IMAGE_PULL_FAILED")
    );
    signed_in.pull_image(&image, &log, &cancel).await?;
    assert!(anonymous.remove_image(&image).await);
    let directory = tempfile::tempdir().map_err(ferrodock_core::AppError::internal)?;
    let dockerfile = format!("FROM {image}\n");
    std::fs::write(directory.path().join("Dockerfile"), dockerfile)
        .map_err(ferrodock_core::AppError::internal)?;
    assert_eq!(
        code(build_from(&anonymous, directory.path(), &log).await),
        Some("IMAGE_BUILD_FAILED")
    );
    build_from(&signed_in, directory.path(), &log).await
}

fn signed_in(docker: &DockerEngine, login: RegistryLogin) -> DockerEngine {
    docker.clone().with_logins(RegistryLogins::new(vec![login]))
}
