use ferrodock_core::{AppResult, Id};
use serde_json::json;

use super::service::{CopyTarget, OrganizingRepos, taken};
use crate::audit::{Actor, AuditLog};
use crate::auth::Role;
use crate::databases::{Database, DatabaseService, NewDatabaseInput};

#[derive(Clone)]
pub struct DatabaseOrganizer {
    repos: OrganizingRepos,
    databases: DatabaseService,
    audit: AuditLog,
}

impl std::fmt::Debug for DatabaseOrganizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DatabaseOrganizer")
    }
}

impl DatabaseOrganizer {
    pub fn new(repos: OrganizingRepos, databases: DatabaseService, audit: AuditLog) -> Self {
        Self {
            repos,
            databases,
            audit,
        }
    }

    pub async fn clone_database(
        &self,
        actor: Actor<'_>,
        id: Id,
        target: CopyTarget,
    ) -> AppResult<Database> {
        let source = self.databases.get(actor.principal, id).await?;
        self.repos
            .reachable_environment(actor.principal, target.environment_id)
            .await?;
        let input = NewDatabaseInput {
            name: target.name,
            server_id: source.server_id,
            engine: source.engine,
            version: Some(source.version),
            database_name: Some(source.database_name),
            username: Some(source.username),
        };
        let copy = self
            .databases
            .create(actor, target.environment_id, input)
            .await?;
        self.databases
            .set_limits(actor, copy.id, source.limits)
            .await
    }

    pub async fn move_database(
        &self,
        actor: Actor<'_>,
        id: Id,
        environment_id: Id,
    ) -> AppResult<Database> {
        actor.principal.require(Role::Developer)?;
        self.databases.get(actor.principal, id).await?;
        self.repos
            .reachable_environment(actor.principal, environment_id)
            .await?;
        self.repos
            .organizing
            .move_database(id, environment_id)
            .await
            .map_err(taken("DATABASE_EXISTS"))?;
        let metadata = json!({ "environment_id": environment_id });
        self.audit
            .change(actor, "database.moved", id, metadata)
            .await;
        self.databases.get(actor.principal, id).await
    }
}
