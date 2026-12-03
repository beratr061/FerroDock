use ferrodock_domain::git_connections::{
    GitConnectionRecord, GithubAppStart, HookState, HostKind, Repository, TokenConnectionInput,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TokenHostDto {
    Gitlab,
    Gitea,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GitConnectionDto {
    pub id: Uuid,
    pub kind: String,
    pub name: String,
    pub base_url: String,
    pub app_url: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub last_delivery_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: OffsetDateTime,
}

#[derive(Deserialize, ToSchema)]
pub struct ConnectGitHostRequest {
    pub kind: TokenHostDto,
    pub name: String,
    pub base_url: String,
    pub token: String,
}

#[derive(Deserialize, ToSchema)]
pub struct GitTokenRequest {
    pub token: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GitRepositoryDto {
    pub path: String,
    pub default_branch: String,
    pub private: bool,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct GitRepositoryQuery {
    pub repository: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct StartGithubAppRequest {
    pub organization: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct GithubAppStartDto {
    pub action: String,
    pub manifest: String,
}

#[derive(Deserialize, ToSchema)]
pub struct FinishGithubAppRequest {
    pub code: String,
    pub state: String,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RepositoryHookDto {
    Managed,
    Installed,
    Missing,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RepositoryHookStateDto {
    pub state: RepositoryHookDto,
}

impl std::fmt::Debug for ConnectGitHostRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConnectGitHostRequest")
    }
}

impl std::fmt::Debug for GitTokenRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GitTokenRequest")
    }
}

impl std::fmt::Debug for FinishGithubAppRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FinishGithubAppRequest")
    }
}

impl From<GitConnectionRecord> for GitConnectionDto {
    fn from(record: GitConnectionRecord) -> Self {
        Self {
            id: record.id.as_uuid(),
            kind: record.kind,
            name: record.name,
            base_url: record.base_url,
            app_url: record.app_url,
            last_delivery_at: record.last_delivery_at,
            created_at: record.created_at,
        }
    }
}

impl From<ConnectGitHostRequest> for TokenConnectionInput {
    fn from(request: ConnectGitHostRequest) -> Self {
        Self {
            kind: match request.kind {
                TokenHostDto::Gitlab => HostKind::Gitlab,
                TokenHostDto::Gitea => HostKind::Gitea,
            },
            name: request.name,
            base_url: request.base_url,
            token: request.token.into(),
        }
    }
}

impl From<Repository> for GitRepositoryDto {
    fn from(repository: Repository) -> Self {
        Self {
            path: repository.path,
            default_branch: repository.default_branch,
            private: repository.private,
        }
    }
}

impl From<GithubAppStart> for GithubAppStartDto {
    fn from(start: GithubAppStart) -> Self {
        Self {
            action: start.action,
            manifest: start.manifest,
        }
    }
}

impl From<HookState> for RepositoryHookStateDto {
    fn from(state: HookState) -> Self {
        Self {
            state: match state {
                HookState::Managed => RepositoryHookDto::Managed,
                HookState::Installed => RepositoryHookDto::Installed,
                HookState::Missing => RepositoryHookDto::Missing,
            },
        }
    }
}
