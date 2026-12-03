use std::collections::HashMap;

use bollard::models::{NetworkConnectRequest, NetworkCreateRequest, NetworkDisconnectRequest};
use bollard::query_parameters::{ListContainersOptionsBuilder, ListNetworksOptionsBuilder};
use ferrodock_core::{AppResult, Id};

use super::naming::isolated_network;
use super::{COMPOSE_PROJECT_LABEL, CONTROL_PLANE_PROJECT, DockerEngine, docker_error};

const ISOLATED_LABEL: &str = "ferrodock.isolated";
const COMPOSE_SERVICE_LABEL: &str = "com.docker.compose.service";
const PROXY_SERVICE: &str = "traefik";

impl DockerEngine {
    pub async fn open_isolated_network(&self, application_id: Id) -> AppResult<String> {
        let name = isolated_network(application_id);
        if self.client.inspect_network(&name, None).await.is_err() {
            let labels = HashMap::from([(ISOLATED_LABEL.to_owned(), application_id.to_string())]);
            let request = NetworkCreateRequest {
                name: name.clone(),
                driver: Some("bridge".to_owned()),
                labels: Some(labels),
                ..NetworkCreateRequest::default()
            };
            self.client
                .create_network(request)
                .await
                .map_err(docker_error)?;
        }
        self.join_proxy(&name).await?;
        Ok(name)
    }

    pub async fn close_isolated_network(&self, application_id: Id) -> AppResult<()> {
        let name = isolated_network(application_id);
        let Ok(network) = self.client.inspect_network(&name, None).await else {
            return Ok(());
        };
        for container in network.containers.unwrap_or_default().into_keys() {
            let request = NetworkDisconnectRequest {
                container,
                force: Some(true),
            };
            self.client
                .disconnect_network(&name, request)
                .await
                .map_err(docker_error)?;
        }
        self.client
            .remove_network(&name)
            .await
            .map_err(docker_error)
    }

    pub async fn rejoin_proxy(&self) -> AppResult<()> {
        let filters = HashMap::from([("label", vec![ISOLATED_LABEL])]);
        let options = ListNetworksOptionsBuilder::new().filters(&filters).build();
        let networks = self
            .client
            .list_networks(Some(options))
            .await
            .map_err(docker_error)?;
        for name in networks.into_iter().filter_map(|network| network.name) {
            self.join_proxy(&name).await?;
        }
        Ok(())
    }

    async fn join_proxy(&self, network: &str) -> AppResult<()> {
        for (id, networks) in self.proxy_containers().await? {
            if networks.iter().any(|joined| joined == network) {
                continue;
            }
            let request = NetworkConnectRequest {
                container: id,
                ..NetworkConnectRequest::default()
            };
            self.client
                .connect_network(network, request)
                .await
                .map_err(docker_error)?;
        }
        Ok(())
    }

    pub(super) async fn proxy_containers(&self) -> AppResult<Vec<(String, Vec<String>)>> {
        let labels = vec![
            format!("{COMPOSE_PROJECT_LABEL}={CONTROL_PLANE_PROJECT}"),
            format!("{COMPOSE_SERVICE_LABEL}={PROXY_SERVICE}"),
        ];
        let options = ListContainersOptionsBuilder::new()
            .filters(&HashMap::from([("label", labels)]))
            .build();
        let containers = self
            .client
            .list_containers(Some(options))
            .await
            .map_err(docker_error)?;
        Ok(containers
            .into_iter()
            .filter_map(|container| {
                let networks = container.network_settings.and_then(|it| it.networks);
                let names = networks.unwrap_or_default().into_keys().collect();
                container.id.map(|id| (id, names))
            })
            .collect())
    }
}
