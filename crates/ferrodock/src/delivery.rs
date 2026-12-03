use std::sync::Arc;

use ferrodock_core::config::{AppConfig, ProxyMode};
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::deployments::{DeploymentRepos, DeploymentService};
use ferrodock_domain::domains::{DomainService, DomainSettings};
use ferrodock_domain::servers::Fleet;
use ferrodock_domain::webhooks::WebhookService;
use ferrodock_engine::deploy::DeployContext;
use ferrodock_infra::proxy::ProxyRoutes;

pub fn proxy_routes(config: &AppConfig) -> ProxyRoutes {
    let enabled = config.proxy == ProxyMode::Traefik;
    ProxyRoutes::new(enabled.then(|| config.proxy_dir.clone()))
}

pub fn panel_host(config: &AppConfig) -> Option<String> {
    let url = config.public_url.as_deref()?;
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', ':']).next()?;
    Some(host.to_ascii_lowercase())
}

pub fn domain_service(
    config: &AppConfig,
    store: &PgStore,
    fleet: Fleet,
    audit: AuditLog,
) -> DomainService {
    let settings = DomainSettings {
        public_ip: config.public_ip,
        panel_host: panel_host(config),
    };
    let repos = (
        Arc::new(store.clone()) as Arc<dyn ferrodock_db::DomainRepo>,
        Arc::new(store.clone()) as Arc<dyn ferrodock_db::ApplicationRepo>,
    );
    DomainService::new(repos, fleet, settings, audit)
}

pub fn deployment_services(
    store: &PgStore,
    deploy: &DeployContext,
    audit: AuditLog,
) -> (DeploymentService, WebhookService) {
    let repos = DeploymentRepos {
        deployments: Arc::new(store.clone()),
        applications: Arc::new(store.clone()),
        jobs: Arc::new(store.clone()),
    };
    let deployments = DeploymentService::new(
        repos,
        deploy.logs.clone(),
        audit.clone(),
        deploy.hub.clone(),
    );
    let webhooks = WebhookService::new(
        (Arc::new(store.clone()), Arc::new(store.clone())),
        deployments.clone(),
        deploy.secrets.clone(),
        audit,
    );
    (deployments, webhooks)
}
