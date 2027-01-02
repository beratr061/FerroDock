use std::sync::Arc;

use ferrodock_core::{AppResult, Id};
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::databases::{DatabaseService, DatabaseServiceParts, NewDatabaseInput};
use ferrodock_domain::projects::{NewProjectInput, ProjectService};
use ferrodock_domain::scheduled_backups::{ScheduledBackupParts, ScheduledBackupService};
use ferrodock_domain::servers::Fleet;
use ferrodock_infra::deploy_log::DeployLogs;
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::proxy::ProxyRoutes;

use crate::common;

pub fn backups(store: &Arc<PgStore>) -> AppResult<ScheduledBackupService> {
    let root = std::env::temp_dir().join(format!("fd-db-backups-{}", Id::new()));
    Ok(ScheduledBackupService::new(ScheduledBackupParts {
        databases: store.clone(),
        applications: store.clone(),
        runtime_configs: store.clone(),
        destinations: store.clone(),
        policies: store.clone(),
        runs: store.clone(),
        jobs: store.clone(),
        secrets: common::secrets()?,
        audit: AuditLog::new(store.clone()),
        events: Arc::new(common::SilentBus),
        local_root: root,
    }))
}

pub async fn database(store: &Arc<PgStore>, actor: Actor<'_>) -> AppResult<Id> {
    let project = ProjectService::new(store.clone(), AuditLog::new(store.clone()))
        .create(
            actor,
            NewProjectInput {
                name: "Shop".to_owned(),
                description: None,
            },
        )
        .await?;
    let service = DatabaseService::new(DatabaseServiceParts {
        repo: store.clone(),
        jobs: store.clone(),
        fleet: Fleet::local(DockerEngine::connect_local()?, ProxyRoutes::new(None)),
        secrets: common::secrets()?,
        logs: DeployLogs::new(std::env::temp_dir().join("fd-db-logs")),
        audit: AuditLog::new(store.clone()),
        public_host: None,
    });
    let input = NewDatabaseInput {
        name: "Orders".to_owned(),
        engine: "postgres".to_owned(),
        ..NewDatabaseInput::default()
    };
    Ok(service
        .create(actor, project.environments[0].id, input)
        .await?
        .id)
}
