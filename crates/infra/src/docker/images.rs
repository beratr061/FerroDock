use std::collections::HashSet;

use bollard::models::NetworkCreateRequest;
use bollard::query_parameters::{
    CreateImageOptionsBuilder, ListImagesOptions, RemoveImageOptionsBuilder,
};
use ferrodock_core::{AppError, AppResult};
use futures_util::StreamExt;
use tokio_util::sync::CancellationToken;

use super::{DockerEngine, docker_error, validate_image};
use crate::deploy_log::DeployLog;
use crate::process::cancelled;

const PRIVATE_IMAGE_HINT: &str =
    "If this image is private, add its registry account under Settings → Registries.";
pub const WORKLOAD_NETWORK: &str = "ferrodock-network";

fn with_default_tag(reference: &str) -> String {
    let name = reference.rsplit('/').next().unwrap_or(reference);
    if name.contains(':') || name.contains('@') {
        reference.to_owned()
    } else {
        format!("{reference}:latest")
    }
}

impl DockerEngine {
    pub async fn ensure_network(&self) -> AppResult<()> {
        if self
            .client
            .inspect_network(WORKLOAD_NETWORK, None)
            .await
            .is_ok()
        {
            return Ok(());
        }
        let request = NetworkCreateRequest {
            name: WORKLOAD_NETWORK.to_owned(),
            driver: Some("bridge".to_owned()),
            ..NetworkCreateRequest::default()
        };
        self.client
            .create_network(request)
            .await
            .map(|_| ())
            .map_err(docker_error)
    }

    pub async fn pull_image(
        &self,
        reference: &str,
        log: &DeployLog,
        cancel: &CancellationToken,
    ) -> AppResult<()> {
        validate_image(reference)?;
        let image = with_default_tag(reference);
        log.step(&format!("Pulling {image}")).await;
        if self.signs_in_for(&image) {
            return self.pull_signed_in(&image, log, cancel).await;
        }
        let options = CreateImageOptionsBuilder::new().from_image(&image).build();
        let mut stream = self.client.create_image(Some(options), None, None);
        let mut last_status = String::new();
        loop {
            let next = tokio::select! {
                () = cancel.cancelled() => return Err(cancelled()),
                next = stream.next() => next,
            };
            let Some(item) = next else { return Ok(()) };
            let info = match item {
                Ok(info) => info,
                Err(error) => {
                    log.line(&error.to_string()).await;
                    log.line(PRIVATE_IMAGE_HINT).await;
                    return Err(AppError::validation("IMAGE_PULL_FAILED").with_source(error));
                }
            };
            let status = info.status.unwrap_or_default();
            if status != last_status && info.progress_detail.is_none_or(|p| p.total.is_none()) {
                log.line(&status).await;
                last_status = status;
            }
        }
    }

    pub async fn pull_or_keep_image(
        &self,
        reference: &str,
        log: &DeployLog,
        cancel: &CancellationToken,
    ) -> AppResult<()> {
        let pulled = self.pull_image(reference, log, cancel).await;
        if pulled.is_ok() || cancel.is_cancelled() || self.image_id(reference).await.is_err() {
            return pulled;
        }
        log.step("Using the copy already on this server").await;
        Ok(())
    }

    pub async fn image_id(&self, reference: &str) -> AppResult<String> {
        self.client
            .inspect_image(reference)
            .await
            .map_err(docker_error)?
            .id
            .ok_or_else(|| AppError::validation("IMAGE_NOT_FOUND"))
    }

    pub async fn present_images(&self) -> AppResult<HashSet<String>> {
        self.client
            .list_images(None::<ListImagesOptions>)
            .await
            .map(|images| images.into_iter().map(|image| image.id).collect())
            .map_err(docker_error)
    }

    pub async fn remove_image(&self, reference: &str) -> bool {
        let options = RemoveImageOptionsBuilder::new().noprune(false).build();
        let removed = self
            .client
            .remove_image(reference, Some(options), None)
            .await;
        if let Err(error) = &removed {
            tracing::debug!(%error, reference, "image not removed");
        }
        removed.is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_latest_only_when_untagged() {
        assert_eq!(with_default_tag("nginx"), "nginx:latest");
        assert_eq!(
            with_default_tag("registry:5000/app"),
            "registry:5000/app:latest"
        );
        assert_eq!(with_default_tag("nginx:1.29"), "nginx:1.29");
        assert_eq!(with_default_tag("nginx@sha256:abc"), "nginx@sha256:abc");
    }
}
