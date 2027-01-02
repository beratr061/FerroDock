use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::registries::RegistryRecord;
use serde_json::json;
use time::OffsetDateTime;
use zeroize::Zeroizing;

use super::{RegistryVault, validate};
use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};
use crate::servers::Fleet;

const MAX_REGISTRIES: usize = 50;

#[derive(Debug, Clone)]
pub struct Registry {
    pub id: Id,
    pub server_id: Option<Id>,
    pub host: String,
    pub username: String,
    pub created_at: OffsetDateTime,
}

pub struct RegistryInput {
    pub host: String,
    pub username: String,
    pub password: Option<Zeroizing<String>>,
    pub server_id: Option<Id>,
}

impl std::fmt::Debug for RegistryInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegistryInput")
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
pub struct RegistryService {
    vault: Arc<RegistryVault>,
    fleet: Fleet,
    audit: AuditLog,
}

impl From<RegistryRecord> for Registry {
    fn from(record: RegistryRecord) -> Self {
        Self {
            id: record.id,
            server_id: record.server_id,
            host: record.host,
            username: record.username,
            created_at: record.created_at,
        }
    }
}

fn host_taken(error: AppError) -> AppError {
    if error.code() == "ALREADY_EXISTS" {
        AppError::conflict("REGISTRY_EXISTS")
    } else {
        error
    }
}

impl RegistryService {
    pub fn new(vault: Arc<RegistryVault>, fleet: Fleet, audit: AuditLog) -> Self {
        Self {
            vault,
            fleet,
            audit,
        }
    }

    pub async fn list(&self, principal: &Principal) -> AppResult<Vec<Registry>> {
        principal.require(Role::Admin)?;
        let records = self.vault.repo.registries(principal.organization_id);
        Ok(records.await?.into_iter().map(Into::into).collect())
    }

    pub async fn create(&self, actor: Actor<'_>, input: RegistryInput) -> AppResult<Registry> {
        if self.list(actor.principal).await?.len() >= MAX_REGISTRIES {
            return Err(AppError::validation("REGISTRY_LIMIT").with_param("max", MAX_REGISTRIES));
        }
        self.save(actor, input, None).await
    }

    pub async fn update(
        &self,
        actor: Actor<'_>,
        id: Id,
        input: RegistryInput,
    ) -> AppResult<Registry> {
        let current = self.owned(actor.principal, id).await?;
        self.save(actor, input, Some(current)).await
    }

    pub async fn delete(&self, actor: Actor<'_>, id: Id) -> AppResult<()> {
        let current = self.owned(actor.principal, id).await?;
        let organization_id = actor.principal.organization_id;
        self.vault.repo.delete_registry(organization_id, id).await?;
        let metadata = json!({ "host": current.host });
        self.audit
            .change(actor, "registry.deleted", id, metadata)
            .await;
        Ok(())
    }

    pub async fn check(&self, principal: &Principal, id: Id) -> AppResult<()> {
        let record = self.owned(principal, id).await?;
        self.sign_in(&record).await
    }

    async fn save(
        &self,
        actor: Actor<'_>,
        input: RegistryInput,
        current: Option<RegistryRecord>,
    ) -> AppResult<Registry> {
        let host = validate::host(&input.host)?;
        let action = if current.is_some() {
            "registry.updated"
        } else {
            "registry.created"
        };
        let record = RegistryRecord {
            id: current.as_ref().map_or_else(Id::new, |record| record.id),
            organization_id: actor.principal.organization_id,
            server_id: input.server_id,
            username: validate::username(&input.username)?,
            password_enc: self.sealed_password(&host, &input, current.as_ref())?,
            created_at: current.map_or_else(OffsetDateTime::now_utc, |record| record.created_at),
            host,
        };
        self.sign_in(&record).await?;
        let save = self.vault.repo.save_registry(record.clone());
        save.await.map_err(host_taken)?;
        let metadata = json!({ "host": record.host, "username": record.username });
        self.audit.change(actor, action, record.id, metadata).await;
        Ok(record.into())
    }

    fn sealed_password(
        &self,
        host: &str,
        input: &RegistryInput,
        current: Option<&RegistryRecord>,
    ) -> AppResult<String> {
        if let Some(password) = &input.password {
            return self.vault.seal(&validate::password(password)?);
        }
        current
            .filter(|record| record.host == host)
            .map(|record| record.password_enc.clone())
            .ok_or_else(|| AppError::validation("REGISTRY_PASSWORD_REQUIRED"))
    }

    async fn sign_in(&self, record: &RegistryRecord) -> AppResult<()> {
        let login = self.vault.open(record)?;
        let host = self
            .fleet
            .owned_host(record.organization_id, record.server_id)
            .await?;
        host.docker.check_login(&login).await
    }

    async fn owned(&self, principal: &Principal, id: Id) -> AppResult<RegistryRecord> {
        principal.require(Role::Admin)?;
        self.vault
            .repo
            .registry(principal.organization_id, id)
            .await?
            .ok_or_else(|| AppError::not_found("REGISTRY_NOT_FOUND"))
    }
}
