use std::collections::{HashMap, HashSet};

use bollard::models::{ContainerSummary, ContainerSummaryStateEnum, ImageSummary, Network};
use bollard::query_parameters::{
    InspectContainerOptions, ListContainersOptionsBuilder, ListImagesOptionsBuilder,
    ListNetworksOptions, ListVolumesOptionsBuilder, RemoveContainerOptionsBuilder,
    RemoveVolumeOptionsBuilder,
};
use ferrodock_core::AppResult;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::{
    COMPOSE_PROJECT_LABEL, CONTROL_PLANE_PROJECT, DockerEngine, WORKLOAD_NETWORK, docker_error,
};

const OWN_LABEL_PREFIX: &str = "ferrodock.";
const ANONYMOUS_VOLUME_LABEL: &str = "com.docker.volume.anonymous";
const BUILT_IN_NETWORKS: [&str; 4] = ["bridge", "host", "none", WORKLOAD_NETWORK];
const SETTLED_AFTER_SECONDS: i64 = 3600;

fn is_ours(labels: &HashMap<String, String>) -> bool {
    labels.keys().any(|key| key.starts_with(OWN_LABEL_PREFIX))
        || labels
            .get(COMPOSE_PROJECT_LABEL)
            .is_some_and(|project| project == CONTROL_PLANE_PROJECT)
}

fn is_leftover_container(container: &ContainerSummary) -> bool {
    let stopped = matches!(
        container.state,
        Some(
            ContainerSummaryStateEnum::EXITED
                | ContainerSummaryStateEnum::DEAD
                | ContainerSummaryStateEnum::CREATED
        )
    );
    stopped && !container.labels.as_ref().is_some_and(is_ours)
}

fn is_settled(created: Option<i64>, finished_at: Option<&str>, now: i64) -> bool {
    let finished = finished_at
        .and_then(|text| OffsetDateTime::parse(text, &Rfc3339).ok())
        .map(OffsetDateTime::unix_timestamp);
    created
        .max(finished)
        .is_some_and(|last_active| now - last_active > SETTLED_AFTER_SECONDS)
}

fn used_images(containers: &[ContainerSummary]) -> HashSet<String> {
    containers
        .iter()
        .flat_map(|container| [container.image_id.clone(), container.image.clone()])
        .flatten()
        .collect()
}

fn is_listed(image: &ImageSummary, references: &HashSet<String>) -> bool {
    references.contains(&image.id) || image.repo_tags.iter().any(|tag| references.contains(tag))
}

fn connected_networks(containers: &[ContainerSummary]) -> HashSet<&str> {
    containers
        .iter()
        .filter_map(|container| container.network_settings.as_ref()?.networks.as_ref())
        .flat_map(|networks| networks.keys().map(String::as_str))
        .collect()
}

fn is_unused_network(network: &Network, connected: &HashSet<&str>) -> bool {
    let name = network.name.as_deref().unwrap_or_default();
    network.scope.as_deref() == Some("local")
        && !BUILT_IN_NETWORKS.contains(&name)
        && !connected.contains(name)
        && !network.labels.as_ref().is_some_and(is_ours)
}

impl DockerEngine {
    async fn all_containers(&self, with_size: bool) -> AppResult<Vec<ContainerSummary>> {
        let options = ListContainersOptionsBuilder::new()
            .all(true)
            .size(with_size)
            .build();
        self.client
            .list_containers(Some(options))
            .await
            .map_err(docker_error)
    }

    async fn has_settled(&self, id: &str, created: Option<i64>, now: i64) -> bool {
        let inspected = self
            .client
            .inspect_container(id, None::<InspectContainerOptions>)
            .await;
        let Ok(state) = inspected.map(|container| container.state) else {
            return false;
        };
        let finished_at = state.and_then(|state| state.finished_at);
        is_settled(created, finished_at.as_deref(), now)
    }

    pub async fn remove_stopped_containers(&self, now: i64) -> AppResult<i64> {
        let mut reclaimed = 0;
        for container in self.all_containers(true).await? {
            let Some(id) = container
                .id
                .as_deref()
                .filter(|_| is_leftover_container(&container))
            else {
                continue;
            };
            if !self.has_settled(id, container.created, now).await {
                continue;
            }
            let options = RemoveContainerOptionsBuilder::new().force(false).build();
            match self.client.remove_container(id, Some(options)).await {
                Ok(()) => reclaimed += container.size_rw.unwrap_or(0),
                Err(error) => tracing::debug!(%error, id, "container not removed"),
            }
        }
        Ok(reclaimed)
    }

    pub async fn remove_unused_images(&self, protected: &HashSet<String>) -> AppResult<i64> {
        let used = used_images(&self.all_containers(false).await?);
        let options = ListImagesOptionsBuilder::new().shared_size(true).build();
        let images = self
            .client
            .list_images(Some(options))
            .await
            .map_err(docker_error)?;
        let mut reclaimed = 0;
        for image in images {
            if is_listed(&image, &used) || is_listed(&image, protected) {
                continue;
            }
            if self.remove_every_tag(&image).await {
                reclaimed += image.size - image.shared_size.max(0);
            }
        }
        Ok(reclaimed)
    }

    async fn remove_every_tag(&self, image: &ImageSummary) -> bool {
        let mut removed = false;
        for tag in &image.repo_tags {
            removed |= self.remove_image(tag).await;
        }
        if image.repo_tags.is_empty() {
            removed = self.remove_image(&image.id).await;
        }
        removed
    }

    pub async fn remove_unused_networks(&self) -> AppResult<()> {
        let containers = self.all_containers(false).await?;
        let connected = connected_networks(&containers);
        let networks = self
            .client
            .list_networks(None::<ListNetworksOptions>)
            .await
            .map_err(docker_error)?;
        for network in &networks {
            if !is_unused_network(network, &connected) {
                continue;
            }
            let id = network.id.as_deref().unwrap_or_default();
            if let Err(error) = self.client.remove_network(id).await {
                tracing::debug!(%error, id, "network not removed");
            }
        }
        Ok(())
    }

    pub async fn remove_anonymous_volumes(&self) -> AppResult<()> {
        let filters = HashMap::from([
            ("dangling", vec!["true"]),
            ("label", vec![ANONYMOUS_VOLUME_LABEL]),
        ]);
        let options = ListVolumesOptionsBuilder::new().filters(&filters).build();
        let listed = self
            .client
            .list_volumes(Some(options))
            .await
            .map_err(docker_error)?;
        for volume in listed.volumes.unwrap_or_default() {
            let options = RemoveVolumeOptionsBuilder::new().force(false).build();
            if let Err(error) = self.client.remove_volume(&volume.name, Some(options)).await {
                tracing::debug!(%error, volume = volume.name, "volume not removed");
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
