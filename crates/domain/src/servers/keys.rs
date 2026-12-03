use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::servers::SshKeyRecord;
use ferrodock_infra::git::generate_deploy_key;
use ferrodock_infra::ssh::{SshKey, import_key};
use serde_json::json;
use time::OffsetDateTime;

use super::input::SshKeyInput;
use super::service::ServerService;
use crate::audit::Actor;
use crate::auth::{Principal, Role};
use crate::text::{clean_name, slugify};

const MAX_KEYS: usize = 50;
const KEY_COMMENT: &str = "ferrodock";

fn name_taken(error: AppError) -> AppError {
    if error.code() == "ALREADY_EXISTS" {
        AppError::conflict("SSH_KEY_EXISTS")
    } else {
        error
    }
}

fn key_pair(name: &str, input: &SshKeyInput) -> AppResult<SshKey> {
    if let Some(pem) = &input.private_key {
        let passphrase = input.passphrase.as_deref().map(String::as_str);
        return import_key(pem, passphrase.filter(|value| !value.is_empty()));
    }
    let generated = generate_deploy_key(&format!("{KEY_COMMENT}-{}", slugify(name)));
    Ok(SshKey {
        public_openssh: generated.public_openssh,
        private_openssh: generated.private_openssh,
    })
}

impl ServerService {
    pub async fn ssh_keys(&self, principal: &Principal) -> AppResult<Vec<SshKeyRecord>> {
        principal.require(Role::Owner)?;
        self.parts.repo.ssh_keys(principal.organization_id).await
    }

    pub async fn add_ssh_key(
        &self,
        actor: Actor<'_>,
        input: SshKeyInput,
    ) -> AppResult<SshKeyRecord> {
        actor.principal.require(Role::Owner)?;
        let organization_id = actor.principal.organization_id;
        if self.parts.repo.ssh_keys(organization_id).await?.len() >= MAX_KEYS {
            return Err(AppError::validation("SSH_KEY_LIMIT").with_param("max", MAX_KEYS));
        }
        let name = clean_name(&input.name, "SSH_KEY_NAME_INVALID")?;
        let pair = key_pair(&name, &input)?;
        let sealed = self
            .parts
            .secrets
            .encrypt(pair.private_openssh.as_bytes())?;
        let key = SshKeyRecord {
            id: Id::new(),
            organization_id,
            public_key: pair.public_openssh,
            private_enc: sealed,
            last_used_at: None,
            created_at: OffsetDateTime::now_utc(),
            name,
        };
        self.parts
            .repo
            .add_ssh_key(key.clone())
            .await
            .map_err(name_taken)?;
        let metadata = json!({ "name": key.name, "imported": input.private_key.is_some() });
        self.parts
            .audit
            .change(actor, "ssh_key.created", key.id, metadata)
            .await;
        Ok(key)
    }

    pub async fn delete_ssh_key(&self, actor: Actor<'_>, id: Id) -> AppResult<()> {
        actor.principal.require(Role::Owner)?;
        let organization_id = actor.principal.organization_id;
        let key = self
            .parts
            .repo
            .ssh_key(organization_id, id)
            .await?
            .ok_or_else(|| AppError::not_found("SSH_KEY_NOT_FOUND"))?;
        if !self.parts.repo.delete_ssh_key(organization_id, id).await? {
            return Err(AppError::conflict("SSH_KEY_IN_USE"));
        }
        let metadata = json!({ "name": key.name });
        self.parts
            .audit
            .change(actor, "ssh_key.deleted", id, metadata)
            .await;
        Ok(())
    }
}
