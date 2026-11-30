use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::{ApplicationRecord, GitCredentialRecord, SourceRecord};
use ferrodock_infra::git::{GitTransport, parse_repository_url};
use zeroize::Zeroizing;

use super::service::ApplicationService;
use crate::audit::Actor;
use crate::auth::{Principal, Role};

const MAX_USERNAME_CHARS: usize = 100;
const MAX_TOKEN_CHARS: usize = 1000;

#[derive(Debug)]
pub struct GitCredentialInput {
    pub username: String,
    pub token: Zeroizing<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCredentialStatus {
    pub username: Option<String>,
}

fn printable(value: &str, max: usize) -> bool {
    !value.is_empty()
        && value.chars().count() <= max
        && !value.chars().any(|c| c.is_control() || c.is_whitespace())
}

fn https_source(record: &ApplicationRecord) -> AppResult<()> {
    match &record.source {
        SourceRecord::Git(git) if parse_repository_url(&git.url)? == GitTransport::Https => Ok(()),
        _ => Err(AppError::validation("GIT_CREDENTIAL_NOT_APPLICABLE")),
    }
}

impl ApplicationService {
    pub async fn git_credential(
        &self,
        principal: &Principal,
        id: Id,
    ) -> AppResult<GitCredentialStatus> {
        self.owned(principal, id).await?;
        let stored = self.repo.git_credential(id).await?;
        Ok(GitCredentialStatus {
            username: stored.map(|credential| credential.username),
        })
    }

    pub async fn set_git_credential(
        &self,
        actor: Actor<'_>,
        id: Id,
        input: GitCredentialInput,
    ) -> AppResult<GitCredentialStatus> {
        actor.principal.require(Role::Developer)?;
        let record = self.owned(actor.principal, id).await?;
        https_source(&record)?;
        let username = input.username.trim().to_owned();
        if !printable(&username, MAX_USERNAME_CHARS) || !printable(&input.token, MAX_TOKEN_CHARS) {
            return Err(AppError::validation("GIT_CREDENTIAL_INVALID"));
        }
        let credential = GitCredentialRecord {
            username: username.clone(),
            token_enc: self.secrets.encrypt(input.token.as_bytes())?,
        };
        self.repo.set_git_credential(id, Some(credential)).await?;
        self.changed(actor, "application.git_credential_set", &record)
            .await;
        Ok(GitCredentialStatus {
            username: Some(username),
        })
    }

    pub async fn clear_git_credential(&self, actor: Actor<'_>, id: Id) -> AppResult<()> {
        actor.principal.require(Role::Developer)?;
        let record = self.owned(actor.principal, id).await?;
        self.repo.set_git_credential(id, None).await?;
        self.changed(actor, "application.git_credential_cleared", &record)
            .await;
        Ok(())
    }
}
