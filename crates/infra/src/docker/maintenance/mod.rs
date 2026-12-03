use std::collections::HashMap;

use bollard::models::{ContainerCreateBody, HostConfig, RestartPolicy, RestartPolicyNameEnum};
use bollard::query_parameters::{CreateContainerOptionsBuilder, RemoveContainerOptionsBuilder};
use ferrodock_core::AppResult;

use super::images::WORKLOAD_NETWORK;
use super::workload_options::WorkloadFile;
use super::{DockerEngine, MANAGED_LABEL, docker_error};

pub const MAINTENANCE_HOST: &str = "ferrodock-maintenance";
pub const MAINTENANCE_PORT: u16 = 80;
const IMAGE: &str = "nginx:1.31-alpine";
const MEMORY_BYTES: i64 = 32 * 1024 * 1024;
const CONFIG: &str = include_str!("nginx.conf");
const STYLES: &str = include_str!("page.css");
const TEXTS: [(&str, &str, &str); 2] = [
    (
        "en",
        "Down for maintenance",
        "We are working on this site. Please try again in a few minutes.",
    ),
    (
        "tr",
        "Bakımdayız",
        "Bu site üzerinde çalışıyoruz. Lütfen birkaç dakika sonra yeniden deneyin.",
    ),
];

fn page(language: &str, title: &str, text: &str) -> String {
    format!(
        "<!doctype html><html lang=\"{language}\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta name=\"robots\" content=\"noindex\"><title>{title}</title>\
         <style>{STYLES}</style></head><body><h1>{title}</h1><p>{text}</p></body></html>"
    )
}

fn files() -> Vec<WorkloadFile> {
    let pages = TEXTS.map(|(language, title, text)| WorkloadFile {
        path: format!("/srv/maintenance/{language}.html"),
        content: page(language, title, text).into_bytes(),
    });
    let config = WorkloadFile {
        path: "/etc/nginx/conf.d/default.conf".to_owned(),
        content: CONFIG.as_bytes().to_vec(),
    };
    pages.into_iter().chain([config]).collect()
}

fn body() -> ContainerCreateBody {
    ContainerCreateBody {
        image: Some(IMAGE.to_owned()),
        labels: Some(HashMap::from([(
            MANAGED_LABEL.to_owned(),
            "true".to_owned(),
        )])),
        host_config: Some(HostConfig {
            network_mode: Some(WORKLOAD_NETWORK.to_owned()),
            memory: Some(MEMORY_BYTES),
            restart_policy: Some(RestartPolicy {
                name: Some(RestartPolicyNameEnum::UNLESS_STOPPED),
                maximum_retry_count: None,
            }),
            ..HostConfig::default()
        }),
        ..ContainerCreateBody::default()
    }
}

impl DockerEngine {
    pub async fn start_maintenance_page(&self) -> AppResult<()> {
        if self
            .client
            .inspect_container(MAINTENANCE_HOST, None)
            .await
            .is_ok()
        {
            return self.start_workload(MAINTENANCE_HOST).await;
        }
        self.ensure_network().await?;
        self.ensure_image(IMAGE).await?;
        let options = CreateContainerOptionsBuilder::new()
            .name(MAINTENANCE_HOST)
            .build();
        let created = self
            .client
            .create_container(Some(options), body())
            .await
            .map_err(docker_error)?;
        let started = self.prepare_and_start(&created.id, &files()).await;
        if started.is_err() {
            self.stop_maintenance_page().await;
        }
        started
    }

    pub async fn stop_maintenance_page(&self) {
        let remove = RemoveContainerOptionsBuilder::new().force(true).build();
        let _ = self
            .client
            .remove_container(MAINTENANCE_HOST, Some(remove))
            .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_the_server_picks_has_a_page() {
        let packed = files();
        for language in ["en", "tr"] {
            assert!(CONFIG.contains(&format!("{language};")));
            let path = format!("/srv/maintenance/{language}.html");
            assert!(packed.iter().any(|file| file.path == path));
        }
    }
}
