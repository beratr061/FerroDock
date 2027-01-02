use std::collections::HashMap;

use bollard::models::{ContainerCreateBody, HostConfigLogConfig};
use bollard::query_parameters::CreateContainerOptionsBuilder;
use ferrodock_core::AppResult;

use super::{DockerEngine, docker_error};

const LIMITED_DRIVER: &str = "json-file";
const MAX_SIZE: &str = "10m";
const MAX_FILES: &str = "3";

pub(super) fn log_limits() -> HostConfigLogConfig {
    HostConfigLogConfig {
        typ: Some(LIMITED_DRIVER.to_owned()),
        config: Some(HashMap::from([
            ("max-size".to_owned(), MAX_SIZE.to_owned()),
            ("max-file".to_owned(), MAX_FILES.to_owned()),
        ])),
    }
}

impl DockerEngine {
    pub(super) async fn log_limits(&self) -> AppResult<Option<HostConfigLogConfig>> {
        let info = self.client.info().await.map_err(docker_error)?;
        let limited = info.logging_driver.as_deref() == Some(LIMITED_DRIVER);
        Ok(limited.then(log_limits))
    }

    pub(super) async fn create_with_limited_logs(
        &self,
        name: &str,
        mut body: ContainerCreateBody,
    ) -> AppResult<String> {
        let limits = self.log_limits().await?;
        body.host_config.get_or_insert_default().log_config = limits;
        let options = CreateContainerOptionsBuilder::new().name(name).build();
        self.client
            .create_container(Some(options), body)
            .await
            .map(|created| created.id)
            .map_err(docker_error)
    }
}
