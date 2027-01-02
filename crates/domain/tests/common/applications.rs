use std::sync::Arc;

use ferrodock_core::{AppResult, Id};
use ferrodock_db::pg::PgStore;
use ferrodock_domain::applications::{
    ApplicationService, ApplicationServiceParts, NewApplicationInput, Runtime, SourceInput,
};
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::git_connections::{GitConnections, GitHosts};
use ferrodock_domain::projects::{NewProjectInput, ProjectService};
use ferrodock_domain::servers::Fleet;
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::proxy::ProxyRoutes;

use crate::common::secrets;

pub async fn application_in(
    store: &Arc<PgStore>,
    actor: Actor<'_>,
    project: &str,
) -> AppResult<Id> {
    let audit = AuditLog::new(store.clone());
    let project_input = NewProjectInput {
        name: project.to_owned(),
        description: None,
    };
    let project = ProjectService::new(store.clone(), audit.clone())
        .create(actor, project_input)
        .await?;
    let runtime = Runtime::new(
        Fleet::local(DockerEngine::connect_local()?, ProxyRoutes::new(None)),
        std::env::temp_dir(),
    );
    let connections = GitConnections::new(store.clone(), secrets()?, GitHosts::new("test")?, None);
    let service = ApplicationService::new(ApplicationServiceParts {
        repo: store.clone(),
        secrets: secrets()?,
        audit,
        runtime,
        connections,
        jobs: store.clone(),
    });
    let input = NewApplicationInput {
        name: "web".to_owned(),
        description: None,
        source: SourceInput::Image("nginx".to_owned()),
        strategy: None,
        server_id: None,
    };
    Ok(service
        .create(actor, project.environments[0].id, input)
        .await?
        .id)
}
