use std::sync::Arc;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::{ApplicationRepo, VariableRepo};
use serde_json::json;

use super::vault::{Variable, VariableInput, VariableVault};
use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};

#[derive(Clone)]
pub struct VariableService {
    variables: Arc<dyn VariableRepo>,
    applications: Arc<dyn ApplicationRepo>,
    vault: VariableVault,
    audit: AuditLog,
}

impl std::fmt::Debug for VariableService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VariableService")
    }
}

impl VariableService {
    pub fn new(
        repos: (Arc<dyn VariableRepo>, Arc<dyn ApplicationRepo>),
        secrets: SecretBox,
        audit: AuditLog,
    ) -> Self {
        let (variables, applications) = repos;
        Self {
            variables,
            applications,
            vault: VariableVault::new(secrets),
            audit,
        }
    }

    pub async fn list(
        &self,
        principal: &Principal,
        application_id: Id,
    ) -> AppResult<Vec<Variable>> {
        self.owned(principal, application_id).await?;
        let records = self.variables.list(application_id).await?;
        self.vault.present_all(records)
    }

    pub async fn replace(
        &self,
        actor: Actor<'_>,
        application_id: Id,
        inputs: Vec<VariableInput>,
    ) -> AppResult<Vec<Variable>> {
        actor.principal.require(Role::Developer)?;
        self.owned(actor.principal, application_id).await?;
        let current = self.variables.list(application_id).await?;
        let rows = self.vault.seal_all(&inputs, current)?;
        self.variables.replace(application_id, rows).await?;
        let keys: Vec<&str> = inputs.iter().map(|input| input.key.as_str()).collect();
        self.audit
            .change(
                actor,
                "variables.updated",
                application_id,
                json!({ "keys": keys }),
            )
            .await;
        self.list(actor.principal, application_id).await
    }

    pub async fn reveal(
        &self,
        actor: Actor<'_>,
        application_id: Id,
        key: &str,
    ) -> AppResult<String> {
        actor.principal.require(Role::Developer)?;
        self.owned(actor.principal, application_id).await?;
        let record = self
            .variables
            .list(application_id)
            .await?
            .into_iter()
            .find(|record| record.key == key)
            .ok_or_else(|| AppError::not_found("VARIABLE_NOT_FOUND"))?;
        let value = self.vault.open(&record.value_enc)?;
        self.audit
            .change(
                actor,
                "variables.revealed",
                application_id,
                json!({ "key": key }),
            )
            .await;
        Ok(value)
    }

    async fn owned(&self, principal: &Principal, id: Id) -> AppResult<()> {
        self.applications
            .find(principal.organization_id, id)
            .await?
            .map(|_| ())
            .ok_or_else(|| AppError::not_found("APPLICATION_NOT_FOUND"))
    }
}
