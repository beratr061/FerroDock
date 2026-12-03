use std::path::PathBuf;
use std::sync::Arc;

use ferrodock_core::Id;
use ferrodock_core::crypto::SecretBox;
use ferrodock_core::events::EventBus;
use ferrodock_db::{ApplicationRepo, DeploymentRepo, DomainRepo, RuntimeConfigRepo, VariableRepo};
use ferrodock_domain::git_connections::GitConnections;
use ferrodock_domain::previews::PreviewReporter;
use ferrodock_domain::servers::{Fleet, Host};
use ferrodock_infra::deploy_log::DeployLogs;
use ferrodock_infra::docker::{
    DockerEngine, application_key, application_volume, compose_project, network_alias, short_key,
};
use ferrodock_infra::proxy::ProxyRoutes;
use ferrodock_infra::realtime::{Hub, Signal};
use ferrodock_infra::ssh::SshHost;

#[derive(Clone)]
pub struct DeployContext {
    pub fleet: Fleet,
    pub docker: DockerEngine,
    pub ssh: Option<SshHost>,
    pub applications: Arc<dyn ApplicationRepo>,
    pub deployments: Arc<dyn DeploymentRepo>,
    pub variables: Arc<dyn VariableRepo>,
    pub domains: Arc<dyn DomainRepo>,
    pub runtime_configs: Arc<dyn RuntimeConfigRepo>,
    pub connections: GitConnections,
    pub reporter: PreviewReporter,
    pub proxy: ProxyRoutes,
    pub secrets: SecretBox,
    pub logs: DeployLogs,
    pub hub: Hub,
    pub events: Arc<dyn EventBus>,
    pub data_dir: PathBuf,
}

impl std::fmt::Debug for DeployContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeployContext")
            .field("data_dir", &self.data_dir)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
pub struct Names {
    pub application_id: Id,
    pub application_key: String,
    pub deployment_key: String,
    pub slug: String,
}

impl Names {
    pub fn new(application_id: Id, deployment_id: Id, slug: &str) -> Self {
        Self {
            application_id,
            application_key: application_key(application_id),
            deployment_key: short_key(deployment_id, 8),
            slug: slug.to_owned(),
        }
    }

    pub fn image_tag(&self) -> String {
        format!("fd/{}:{}", self.application_key, self.deployment_key)
    }

    pub fn container(&self) -> String {
        format!(
            "{}-{}-{}",
            self.slug, self.application_key, self.deployment_key
        )
    }

    pub fn volume(&self, name: &str) -> String {
        application_volume(self.application_id, name)
    }

    pub fn alias(&self) -> String {
        network_alias(self.application_id)
    }

    pub fn compose_project(&self) -> String {
        compose_project(self.application_id)
    }
}

impl DeployContext {
    #[must_use]
    pub fn on(&self, host: Host) -> Self {
        Self {
            docker: host.docker,
            proxy: host.proxy,
            ssh: host.ssh,
            ..self.clone()
        }
    }

    pub fn announce(&self, organization_id: Option<Id>, application_id: Id, deployment_id: Id) {
        let signal = Signal::DeploymentStatus {
            application_id,
            deployment_id,
        };
        self.hub.publish(organization_id, signal);
    }

    pub fn build_dir(&self, deployment_id: Id) -> PathBuf {
        self.data_dir.join("builds").join(deployment_id.to_string())
    }

    pub fn known_hosts(&self) -> PathBuf {
        self.data_dir.join("ssh").join("known_hosts")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_stable_docker_names() {
        let names = Names::new(Id::new(), Id::new(), "api");
        assert_eq!(names.application_key.len(), 12);
        assert!(names.image_tag().starts_with("fd/"));
        assert!(names.container().starts_with("api-"));
        assert_eq!(names.alias(), names.compose_project());
    }
}
