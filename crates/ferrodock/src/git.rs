use std::sync::Arc;

use ferrodock_core::AppResult;
use ferrodock_core::config::AppConfig;
use ferrodock_core::crypto::SecretBox;
use ferrodock_db::pg::PgStore;
use ferrodock_domain::applications::Runtime;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::deployments::DeploymentService;
use ferrodock_domain::domains::DomainService;
use ferrodock_domain::git_connections::{GitConnectionService, GitConnections, GitHosts};
use ferrodock_domain::previews::{PreviewParts, PreviewRemover, PreviewReporter, PreviewService};
use ferrodock_domain::webhooks::{ConnectedWebhooks, WebhookService};
use ferrodock_engine::deploy::DeployContext;

pub const USER_AGENT: &str = concat!("FerroDock/", env!("CARGO_PKG_VERSION"));

pub struct GitServices {
    pub connections: GitConnectionService,
    pub webhooks: ConnectedWebhooks,
    pub previews: PreviewService,
}

pub fn connections(
    config: &AppConfig,
    store: &PgStore,
    secrets: SecretBox,
) -> AppResult<GitConnections> {
    let hosts = GitHosts::new(USER_AGENT)?;
    let public_url = config.public_url.clone();
    let repo = Arc::new(store.clone());
    Ok(GitConnections::new(repo, secrets, hosts, public_url))
}

pub fn reporter(store: &PgStore, connections: &GitConnections) -> PreviewReporter {
    PreviewReporter {
        previews: Arc::new(store.clone()),
        domains: Arc::new(store.clone()),
        connections: connections.clone(),
    }
}

pub fn remover(store: &PgStore, deploy: &DeployContext) -> PreviewRemover {
    PreviewRemover {
        previews: Arc::new(store.clone()),
        applications: Arc::new(store.clone()),
        jobs: Arc::new(store.clone()),
        runtime: Runtime::new(deploy.fleet.clone(), deploy.data_dir.clone()),
        reporter: deploy.reporter.clone(),
    }
}

pub fn services(
    store: &PgStore,
    deploy: &DeployContext,
    (deployments, domains, webhooks): (&DeploymentService, &DomainService, &WebhookService),
    audit: &AuditLog,
) -> GitServices {
    let parts = PreviewParts {
        previews: Arc::new(store.clone()),
        applications: Arc::new(store.clone()),
        domain_repo: Arc::new(store.clone()),
        domains: domains.clone(),
        deployments: deployments.clone(),
        remover: remover(store, deploy),
    };
    let previews = PreviewService::new(parts, audit.clone());
    GitServices {
        connections: GitConnectionService::new(deploy.connections.clone(), audit.clone()),
        webhooks: ConnectedWebhooks::new(
            Arc::new(store.clone()),
            deploy.connections.clone(),
            webhooks.clone(),
            previews.clone(),
        ),
        previews,
    }
}
