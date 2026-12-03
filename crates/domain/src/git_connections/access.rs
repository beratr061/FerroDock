use std::sync::Arc;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::GitConnectionRepo;
use ferrodock_db::git_connections::GitConnectionRecord;
use ferrodock_infra::git_hosts::{GitHosts, HostAccount, HostAuth, HostKind, RepositoryLogin};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use super::address::repository_at;
use super::github_app::hook_url;

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum Credentials {
    App { app_id: i64, private_key: String },
    Token { token: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookState {
    Managed,
    Installed,
    Missing,
}

#[derive(Debug)]
pub struct OpenConnection {
    pub id: Id,
    pub organization_id: Id,
    pub account: HostAccount,
}

#[derive(Clone)]
pub struct GitConnections {
    pub(super) repo: Arc<dyn GitConnectionRepo>,
    pub(super) secrets: SecretBox,
    pub hosts: GitHosts,
    pub public_url: Option<String>,
}

impl std::fmt::Debug for GitConnections {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GitConnections")
    }
}

fn not_found() -> AppError {
    AppError::not_found("GIT_CONNECTION_NOT_FOUND")
}

fn corrupted() -> AppError {
    AppError::validation("SECRET_CORRUPTED")
}

impl OpenConnection {
    pub fn repository<'a>(&self, url: &'a str) -> AppResult<&'a str> {
        repository_at(&self.account.base_url, url)
            .ok_or_else(|| AppError::validation("GIT_CONNECTION_MISMATCH"))
    }
}

impl GitConnections {
    pub fn new(
        repo: Arc<dyn GitConnectionRepo>,
        secrets: SecretBox,
        hosts: GitHosts,
        public_url: Option<String>,
    ) -> Self {
        Self {
            repo,
            secrets,
            hosts,
            public_url,
        }
    }

    pub(super) fn seal(&self, credentials: &Credentials) -> AppResult<String> {
        let plain = Zeroizing::new(serde_json::to_vec(credentials).map_err(AppError::internal)?);
        self.secrets.encrypt(&plain)
    }

    pub(super) fn account(&self, record: &GitConnectionRecord) -> AppResult<HostAccount> {
        let plain = self.secrets.decrypt(&record.credentials_enc)?;
        let auth = match serde_json::from_slice(&plain).map_err(|_| corrupted())? {
            Credentials::App {
                app_id,
                private_key,
            } => HostAuth::App {
                app_id,
                private_key: private_key.into(),
            },
            Credentials::Token { token } => HostAuth::Token(token.into()),
        };
        Ok(HostAccount {
            kind: HostKind::parse(&record.kind).ok_or_else(corrupted)?,
            base_url: record.base_url.clone(),
            auth,
        })
    }

    pub async fn owned(&self, organization_id: Id, id: Id) -> AppResult<GitConnectionRecord> {
        self.repo
            .connection(id)
            .await?
            .filter(|record| record.organization_id == organization_id)
            .ok_or_else(not_found)
    }

    pub async fn open(&self, id: Id) -> AppResult<OpenConnection> {
        let record = self.repo.connection(id).await?.ok_or_else(not_found)?;
        Ok(OpenConnection {
            id,
            organization_id: record.organization_id,
            account: self.account(&record)?,
        })
    }

    pub async fn login(&self, id: Id, url: &str) -> AppResult<RepositoryLogin> {
        let connection = self.open(id).await?;
        let repository = connection.repository(url)?;
        self.hosts.login(&connection.account, repository).await
    }

    pub async fn commit_message(&self, id: Id, url: &str, commit: &str) -> AppResult<String> {
        let connection = self.open(id).await?;
        let repository = connection.repository(url)?;
        self.hosts
            .commit_message(&connection.account, repository, commit)
            .await
    }

    pub async fn check_source(&self, organization_id: Id, id: Id, url: &str) -> AppResult<()> {
        let record = self.owned(organization_id, id).await?;
        repository_at(&record.base_url, url)
            .map(|_| ())
            .ok_or_else(|| AppError::validation("GIT_CONNECTION_MISMATCH"))
    }

    pub async fn webhook_secret(&self, id: Id) -> AppResult<Option<Zeroizing<String>>> {
        let Some(record) = self.repo.connection(id).await? else {
            return Ok(None);
        };
        let secret = self.secrets.decrypt(&record.webhook_secret_enc)?;
        let secret = String::from_utf8(secret.to_vec()).map_err(|_| corrupted())?;
        Ok(Some(secret.into()))
    }

    pub async fn hook_state(&self, id: Id, url: &str) -> AppResult<HookState> {
        let connection = self.open(id).await?;
        if connection.account.kind == HostKind::Github {
            return Ok(HookState::Managed);
        }
        let target = self.hook_target(id)?;
        let repository = connection.repository(url)?;
        let installed = self
            .hosts
            .has_hook(&connection.account, repository, &target)
            .await?;
        Ok(if installed {
            HookState::Installed
        } else {
            HookState::Missing
        })
    }

    pub async fn ensure_hook(&self, id: Id, url: &str) -> AppResult<HookState> {
        let state = self.hook_state(id, url).await?;
        if state != HookState::Missing {
            return Ok(state);
        }
        let connection = self.open(id).await?;
        let secret = self.webhook_secret(id).await?.ok_or_else(not_found)?;
        let repository = connection.repository(url)?;
        self.hosts
            .add_hook(
                &connection.account,
                repository,
                &self.hook_target(id)?,
                &secret,
            )
            .await?;
        Ok(HookState::Installed)
    }

    pub(super) fn public_url(&self) -> AppResult<&str> {
        self.public_url
            .as_deref()
            .map(|url| url.trim_end_matches('/'))
            .ok_or_else(|| AppError::validation("GIT_PUBLIC_URL_REQUIRED"))
    }

    fn hook_target(&self, id: Id) -> AppResult<String> {
        Ok(hook_url(self.public_url()?, id))
    }
}
