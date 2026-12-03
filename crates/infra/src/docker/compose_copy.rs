use std::path::Path;

use bollard::models::{ContainerCreateBody, HostConfig, Mount, MountType};
use ferrodock_core::AppResult;

use super::DockerEngine;
use super::helper::helper_labels;
use super::host_access::HELPER_IMAGE;
use crate::git::remove_checkout;
use crate::ssh::SshHost;

const TARGET: &str = "/stack";

fn emptying(directory: &Path) -> ContainerCreateBody {
    let mount = Mount {
        target: Some(TARGET.to_owned()),
        source: Some(directory.to_string_lossy().into_owned()),
        typ: Some(MountType::BIND),
        ..Mount::default()
    };
    ContainerCreateBody {
        image: Some(HELPER_IMAGE.to_owned()),
        cmd: Some(
            ["find", TARGET, "-mindepth", "1", "-delete"]
                .map(str::to_owned)
                .to_vec(),
        ),
        user: Some("0".to_owned()),
        labels: Some(helper_labels()),
        host_config: Some(HostConfig {
            mounts: Some(vec![mount]),
            network_mode: Some("none".to_owned()),
            ..HostConfig::default()
        }),
        ..ContainerCreateBody::default()
    }
}

async fn remove(ssh: Option<&SshHost>, directory: &Path) -> AppResult<()> {
    match ssh {
        Some(ssh) => ssh.remove_path(&directory.to_string_lossy()).await,
        None => remove_checkout(directory).await,
    }
}

pub async fn remove_stack_files(
    docker: &DockerEngine,
    ssh: Option<&SshHost>,
    directory: &Path,
) -> AppResult<()> {
    if remove(ssh, directory).await.is_ok() {
        return Ok(());
    }
    docker.ensure_image(HELPER_IMAGE).await?;
    docker
        .run_helper(emptying(directory), "SERVER_WRITE_FAILED")
        .await?;
    remove(ssh, directory).await
}
