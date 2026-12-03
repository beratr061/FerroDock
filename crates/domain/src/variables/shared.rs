use std::sync::Arc;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::variables::SharedOwner;
use ferrodock_db::{ApplicationRepo, ProjectRepo, VariableRepo};
use serde_json::json;

use super::vault::{Variable, VariableInput, VariableVault};
use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedScope {
    Organization,
    Project(Id),
    Environment(Id),
}

#[derive(Clone)]
pub struct SharedRepos {
    pub variables: Arc<dyn VariableRepo>,
    pub applications: Arc<dyn ApplicationRepo>,
    pub projects: Arc<dyn ProjectRepo>,
}

impl std::fmt::Debug for SharedRepos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SharedRepos")
    }
}

#[derive(Clone)]
pub struct SharedVariableService {
    repos: SharedRepos,
    vault: VariableVault,
    audit: AuditLog,
}

impl std::fmt::Debug for SharedVariableService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SharedVariableService")
    }
}

fn owner_id(owner: SharedOwner) -> Id {
    match owner {
        SharedOwner::Organization(id) | SharedOwner::Project(id) | SharedOwner::Environment(id) => {
            id
        }
    }
}

impl SharedVariableService {
    pub fn new(repos: SharedRepos, secrets: SecretBox, audit: AuditLog) -> Self {
        Self {
            repos,
            vault: VariableVault::new(secrets),
            audit,
        }
    }

    async fn owner(&self, principal: &Principal, scope: SharedScope) -> AppResult<SharedOwner> {
        let organization = principal.organization_id;
        match scope {
            SharedScope::Organization => {
                principal.require_project(None)?;
                Ok(SharedOwner::Organization(organization))
            }
            SharedScope::Project(id) => {
                principal.require_project(Some(id))?;
                let found = self.repos.projects.find(organization, id).await?;
                found
                    .map(|_| SharedOwner::Project(id))
                    .ok_or_else(|| AppError::not_found("PROJECT_NOT_FOUND"))
            }
            SharedScope::Environment(id) => {
                let applications = &self.repos.applications;
                let found = applications.environment_project(organization, id).await?;
                let project_id =
                    found.ok_or_else(|| AppError::not_found("ENVIRONMENT_NOT_FOUND"))?;
                principal.require_project(Some(project_id))?;
                Ok(SharedOwner::Environment(id))
            }
        }
    }

    pub async fn list(
        &self,
        principal: &Principal,
        scope: SharedScope,
    ) -> AppResult<Vec<Variable>> {
        let owner = self.owner(principal, scope).await?;
        self.vault
            .present_all(self.repos.variables.shared(owner).await?)
    }

    pub async fn replace(
        &self,
        actor: Actor<'_>,
        scope: SharedScope,
        inputs: Vec<VariableInput>,
    ) -> AppResult<Vec<Variable>> {
        actor.principal.require(Role::Developer)?;
        let owner = self.owner(actor.principal, scope).await?;
        let current = self.repos.variables.shared(owner).await?;
        let rows = self.vault.seal_all(&inputs, current)?;
        self.repos.variables.replace_shared(owner, rows).await?;
        let keys: Vec<&str> = inputs.iter().map(|input| input.key.as_str()).collect();
        self.audit
            .change(
                actor,
                "variables.shared_updated",
                owner_id(owner),
                json!({ "keys": keys }),
            )
            .await;
        self.list(actor.principal, scope).await
    }

    pub async fn reveal(
        &self,
        actor: Actor<'_>,
        scope: SharedScope,
        key: &str,
    ) -> AppResult<String> {
        actor.principal.require(Role::Developer)?;
        let owner = self.owner(actor.principal, scope).await?;
        let records = self.repos.variables.shared(owner).await?;
        let record = records
            .into_iter()
            .find(|record| record.key == key)
            .ok_or_else(|| AppError::not_found("VARIABLE_NOT_FOUND"))?;
        let value = self.vault.open(&record.value_enc)?;
        self.audit
            .change(
                actor,
                "variables.revealed",
                owner_id(owner),
                json!({ "key": key }),
            )
            .await;
        Ok(value)
    }
}
