use ferrodock_core::crypto::{hex, random_bytes};
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::git_connections::{GitConnectionRecord, NewGitConnection};
use ferrodock_infra::git_hosts::{HostAccount, HostAuth, HostKind, Repository};
use serde_json::json;
use zeroize::Zeroizing;

use super::access::{Credentials, GitConnections};
use super::address::{checked_repository, clean_base_url};
use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};
use crate::text::clean_name;

const MAX_CONNECTIONS: usize = 20;
const MAX_TOKEN_LEN: usize = 1000;

#[derive(Debug)]
pub struct TokenConnectionInput {
    pub kind: HostKind,
    pub name: String,
    pub base_url: String,
    pub token: Zeroizing<String>,
}

#[derive(Debug, Clone)]
pub struct GitConnectionService {
    pub(super) connections: GitConnections,
    audit: AuditLog,
}

pub(super) fn name_taken(error: AppError) -> AppError {
    if error.code() == "ALREADY_EXISTS" {
        AppError::conflict("GIT_CONNECTION_EXISTS")
    } else {
        error
    }
}

fn token_credentials(token: &str) -> AppResult<Credentials> {
    let token = token.trim();
    if token.is_empty()
        || token.len() > MAX_TOKEN_LEN
        || !token.bytes().all(|b| b.is_ascii_graphic())
    {
        return Err(AppError::validation("GIT_CONNECTION_TOKEN_INVALID"));
    }
    Ok(Credentials::Token {
        token: token.to_owned(),
    })
}

impl GitConnectionService {
    pub fn new(connections: GitConnections, audit: AuditLog) -> Self {
        Self { connections, audit }
    }

    pub async fn list(&self, principal: &Principal) -> AppResult<Vec<GitConnectionRecord>> {
        principal.require(Role::Developer)?;
        self.connections
            .repo
            .connections(principal.organization_id)
            .await
    }

    pub async fn connect(
        &self,
        actor: Actor<'_>,
        input: TokenConnectionInput,
    ) -> AppResult<GitConnectionRecord> {
        actor.principal.require(Role::Admin)?;
        if input.kind == HostKind::Github {
            return Err(AppError::validation("GIT_CONNECTION_KIND_INVALID"));
        }
        let organization_id = actor.principal.organization_id;
        let repo = &self.connections.repo;
        if repo.connections(organization_id).await?.len() >= MAX_CONNECTIONS {
            return Err(
                AppError::validation("GIT_CONNECTION_LIMIT").with_param("max", MAX_CONNECTIONS)
            );
        }
        let secret = Zeroizing::new(hex(&random_bytes::<32>()));
        let mut connection = NewGitConnection {
            id: Id::new(),
            organization_id,
            kind: input.kind.as_str().to_owned(),
            name: clean_name(&input.name, "GIT_CONNECTION_NAME_INVALID")?,
            base_url: clean_base_url(&input.base_url)?,
            app_url: None,
            credentials_enc: String::new(),
            webhook_secret_enc: self.connections.secrets.encrypt(secret.as_bytes())?,
        };
        connection.credentials_enc = self
            .verified(input.kind, &connection.base_url, &input.token)
            .await?;
        let record = repo.add_connection(connection).await.map_err(name_taken)?;
        self.created(actor, &record).await;
        Ok(record)
    }

    pub async fn replace_token(&self, actor: Actor<'_>, id: Id, token: &str) -> AppResult<()> {
        actor.principal.require(Role::Admin)?;
        let organization_id = actor.principal.organization_id;
        let record = self.connections.owned(organization_id, id).await?;
        let kind = HostKind::parse(&record.kind)
            .filter(|kind| *kind != HostKind::Github)
            .ok_or_else(|| AppError::validation("GIT_CONNECTION_KIND_INVALID"))?;
        let sealed = self.verified(kind, &record.base_url, token).await?;
        self.connections
            .repo
            .replace_credentials(id, &sealed)
            .await?;
        let metadata = json!({ "name": record.name });
        self.audit
            .change(actor, "git_connection.token_replaced", id, metadata)
            .await;
        Ok(())
    }

    async fn verified(&self, kind: HostKind, base_url: &str, token: &str) -> AppResult<String> {
        let sealed = self.connections.seal(&token_credentials(token)?)?;
        let account = HostAccount {
            kind,
            base_url: base_url.to_owned(),
            auth: HostAuth::Token(token.trim().to_owned().into()),
        };
        self.connections.hosts.verify(&account).await?;
        Ok(sealed)
    }

    pub async fn remove(&self, actor: Actor<'_>, id: Id) -> AppResult<()> {
        actor.principal.require(Role::Admin)?;
        let organization_id = actor.principal.organization_id;
        let record = self.connections.owned(organization_id, id).await?;
        let used = self.connections.repo.connected_applications(id).await?;
        if !used.is_empty() {
            return Err(AppError::conflict("GIT_CONNECTION_IN_USE").with_param("count", used.len()));
        }
        self.connections.repo.remove_connection(id).await?;
        let metadata = json!({ "kind": record.kind, "name": record.name });
        self.audit
            .change(actor, "git_connection.deleted", id, metadata)
            .await;
        Ok(())
    }

    pub async fn repositories(&self, principal: &Principal, id: Id) -> AppResult<Vec<Repository>> {
        principal.require(Role::Developer)?;
        let record = self
            .connections
            .owned(principal.organization_id, id)
            .await?;
        let account = self.connections.account(&record)?;
        self.connections.hosts.repositories(&account).await
    }

    pub async fn branches(
        &self,
        principal: &Principal,
        id: Id,
        repository: &str,
    ) -> AppResult<Vec<String>> {
        principal.require(Role::Developer)?;
        let record = self
            .connections
            .owned(principal.organization_id, id)
            .await?;
        let repository = checked_repository(&record.base_url, repository)?;
        let account = self.connections.account(&record)?;
        self.connections.hosts.branches(&account, repository).await
    }

    pub(super) async fn created(&self, actor: Actor<'_>, record: &GitConnectionRecord) {
        let metadata = json!({
            "kind": record.kind,
            "name": record.name,
            "base_url": record.base_url,
        });
        self.audit
            .change(actor, "git_connection.created", record.id, metadata)
            .await;
    }
}
