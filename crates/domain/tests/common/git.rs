use std::sync::Arc;

use ferrodock_core::{AppResult, Id};
use ferrodock_db::pg::PgStore;
use ferrodock_domain::applications::{
    ApplicationService, ApplicationServiceParts, BuildKind, BuildOptions, GitSourceInput,
    NewApplicationInput, Runtime, SourceInput,
};
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::git_connections::{GitConnections, GitHosts};
use ferrodock_domain::projects::{NewProjectInput, ProjectService};
use ferrodock_domain::servers::Fleet;
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::proxy::ProxyRoutes;

use crate::common;

pub fn connections(store: &Arc<PgStore>) -> AppResult<GitConnections> {
    let hosts = GitHosts::new("test")?;
    let public_url = Some("https://panel.example.com".to_owned());
    let secrets = common::secrets()?;
    Ok(GitConnections::new(
        store.clone(),
        secrets,
        hosts,
        public_url,
    ))
}

pub fn runtime() -> AppResult<Runtime> {
    let fleet = Fleet::local(DockerEngine::connect_local()?, ProxyRoutes::new(None));
    Ok(Runtime::new(fleet, std::env::temp_dir()))
}

pub fn application_service(store: &Arc<PgStore>) -> AppResult<ApplicationService> {
    Ok(ApplicationService::new(ApplicationServiceParts {
        repo: store.clone(),
        secrets: common::secrets()?,
        audit: AuditLog::new(store.clone()),
        runtime: runtime()?,
        connections: connections(store)?,
        jobs: store.clone(),
    }))
}

pub fn git_source(url: &str, connection_id: Option<Id>) -> SourceInput {
    SourceInput::Git(GitSourceInput {
        url: url.to_owned(),
        branch: Some("main".to_owned()),
        build_kind: BuildKind::Dockerfile,
        build_path: None,
        build_context: None,
        options: BuildOptions::default(),
        connection_id,
    })
}

pub async fn create_application(
    store: &Arc<PgStore>,
    actor: Actor<'_>,
    source: SourceInput,
) -> AppResult<Id> {
    let project = NewProjectInput {
        name: "Shop".to_owned(),
        description: None,
    };
    let project = ProjectService::new(store.clone(), AuditLog::new(store.clone()))
        .create(actor, project)
        .await?;
    let input = NewApplicationInput {
        name: "shop".to_owned(),
        description: None,
        source,
        strategy: None,
        server_id: None,
    };
    application_service(store)?
        .create(actor, project.environments[0].id, input)
        .await
        .map(|application| application.id)
}
