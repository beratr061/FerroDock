use std::sync::Arc;

use ferrodock_core::{AppResult, Id};
use ferrodock_db::git_connections::NewGitConnection;
use ferrodock_db::pg::PgStore;
use ferrodock_db::{ApplicationRepo, DomainRepo, GitConnectionRepo};
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::domains::{DomainService, DomainSettings};
use ferrodock_domain::previews::{PreviewParts, PreviewRemover, PreviewReporter, PreviewService};
use ferrodock_domain::servers::Fleet;
use ferrodock_domain::webhooks::{ConnectedWebhooks, Outcome};
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::proxy::ProxyRoutes;
use serde_json::Value;

use crate::{common, git, pushes};

pub const HOST: &str = "https://127.0.0.1:1";
pub const HOOK_SECRET: &str = "shared-hook-secret";

async fn connection(store: &Arc<PgStore>, organization_id: Id) -> AppResult<Id> {
    let secrets = common::secrets()?;
    let connection = NewGitConnection {
        id: Id::new(),
        organization_id,
        kind: "gitea".to_owned(),
        name: "Forge".to_owned(),
        base_url: HOST.to_owned(),
        app_url: None,
        credentials_enc: secrets.encrypt(br#"{"kind":"token","token":"t"}"#)?,
        webhook_secret_enc: secrets.encrypt(HOOK_SECRET.as_bytes())?,
    };
    store.add_connection(connection).await.map(|saved| saved.id)
}

pub fn preview_service(store: &Arc<PgStore>) -> AppResult<PreviewService> {
    let audit = AuditLog::new(store.clone());
    let fleet = Fleet::local(DockerEngine::connect_local()?, ProxyRoutes::new(None));
    let settings = DomainSettings {
        public_ip: Some([203, 0, 113, 7].into()),
        panel_host: None,
    };
    let repos = (
        store.clone() as Arc<dyn DomainRepo>,
        store.clone() as Arc<dyn ApplicationRepo>,
    );
    let remover = PreviewRemover {
        previews: store.clone(),
        applications: store.clone(),
        jobs: store.clone(),
        runtime: git::runtime()?,
        reporter: PreviewReporter {
            previews: store.clone(),
            domains: store.clone(),
            connections: git::connections(store)?,
        },
    };
    let parts = PreviewParts {
        previews: store.clone(),
        applications: store.clone(),
        domain_repo: store.clone(),
        domains: DomainService::new(repos, fleet, settings, audit.clone()),
        deployments: pushes::deployment_service(store),
        remover,
    };
    Ok(PreviewService::new(parts, audit))
}

pub struct Forge {
    pub hooks: ConnectedWebhooks,
    pub connection: Id,
}

impl Forge {
    pub async fn send(&self, event: &str, payload: &Value) -> AppResult<Outcome> {
        let body = payload.to_string();
        let signature = pushes::signature(HOOK_SECRET, body.as_bytes());
        let delivery = pushes::signed(event, &signature, body.as_bytes());
        let outcomes = self.hooks.receive(self.connection, delivery).await?;
        Ok(outcomes
            .into_iter()
            .next()
            .map_or(Outcome::Ignored("none"), |outcome| outcome.outcome))
    }
}

fn forge(store: &Arc<PgStore>, connection: Id) -> AppResult<Forge> {
    let hooks = ConnectedWebhooks::new(
        store.clone(),
        git::connections(store)?,
        pushes::webhook_service(store)?,
        preview_service(store)?,
    );
    Ok(Forge { hooks, connection })
}

pub async fn connected_application(
    store: &Arc<PgStore>,
    actor: Actor<'_>,
) -> AppResult<(Id, Forge)> {
    let connection = connection(store, actor.principal.organization_id).await?;
    let source = git::git_source(&format!("{HOST}/acme/shop.git"), Some(connection));
    let app = git::create_application(store, actor, source).await?;
    Ok((app, forge(store, connection)?))
}
