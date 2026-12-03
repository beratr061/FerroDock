use ferrodock_core::{AppError, AppResult};
use reqwest::Method;
use serde_json::{Value, json};
use time::OffsetDateTime;
use zeroize::Zeroizing;

use super::app_token::app_token;
use super::http::GitHosts;
use super::{HostAccount, HostAuth, HostKind, api_root, encoded};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repository {
    pub path: String,
    pub default_branch: String,
    pub private: bool,
}

pub struct RepositoryLogin {
    pub username: &'static str,
    pub token: Zeroizing<String>,
}

impl std::fmt::Debug for RepositoryLogin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RepositoryLogin")
            .field("username", &self.username)
            .finish_non_exhaustive()
    }
}

pub struct CreatedGithubApp {
    pub app_id: i64,
    pub name: String,
    pub html_url: String,
    pub private_key: Zeroizing<String>,
    pub webhook_secret: Zeroizing<String>,
}

impl std::fmt::Debug for CreatedGithubApp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreatedGithubApp")
            .field("app_id", &self.app_id)
            .finish_non_exhaustive()
    }
}

pub(super) fn unexpected() -> AppError {
    AppError::validation("GIT_HOST_RESPONSE_INVALID")
}

fn text(value: &Value, key: &str) -> AppResult<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(unexpected)
}

fn repository(kind: HostKind, value: &Value) -> Option<Repository> {
    let path_key = if kind == HostKind::Gitlab {
        "path_with_namespace"
    } else {
        "full_name"
    };
    let private = match kind {
        HostKind::Gitlab => value.get("visibility").and_then(Value::as_str) != Some("public"),
        HostKind::Github | HostKind::Gitea => value.get("private")?.as_bool()?,
    };
    Some(Repository {
        path: value.get(path_key)?.as_str()?.to_owned(),
        default_branch: value
            .get("default_branch")
            .and_then(Value::as_str)
            .unwrap_or("main")
            .to_owned(),
        private,
    })
}

fn account_token(account: &HostAccount) -> AppResult<Zeroizing<String>> {
    match &account.auth {
        HostAuth::Token(token) => Ok(token.clone()),
        HostAuth::App {
            app_id,
            private_key,
        } => app_token(
            *app_id,
            private_key,
            OffsetDateTime::now_utc().unix_timestamp(),
        ),
    }
}

impl GitHosts {
    pub async fn create_github_app(
        &self,
        base_url: &str,
        code: &str,
    ) -> AppResult<CreatedGithubApp> {
        let root = api_root(HostKind::Github, base_url);
        let url = format!("{root}/app-manifests/{}/conversions", encoded(code));
        let app = self.page(Method::POST, &url, None, None).await?.body;
        Ok(CreatedGithubApp {
            app_id: app
                .get("id")
                .and_then(Value::as_i64)
                .ok_or_else(unexpected)?,
            name: text(&app, "name")?,
            html_url: text(&app, "html_url")?,
            private_key: text(&app, "pem")?.into(),
            webhook_secret: text(&app, "webhook_secret")?.into(),
        })
    }

    pub async fn verify(&self, account: &HostAccount) -> AppResult<()> {
        let token = account_token(account)?;
        let path = match account.auth {
            HostAuth::App { .. } => "/app",
            HostAuth::Token(_) => "/user",
        };
        self.get(&account.url(path), &token).await.map(|_| ())
    }

    pub async fn repositories(&self, account: &HostAccount) -> AppResult<Vec<Repository>> {
        let mut found: Vec<Repository> = match account.kind {
            HostKind::Github => self.installed_repositories(account).await?,
            HostKind::Gitlab => {
                let query = "/projects?membership=true&archived=false&order_by=last_activity_at&per_page=100";
                let token = account_token(account)?;
                self.all(&account.url(query), &token, "").await?
            }
            HostKind::Gitea => {
                let token = account_token(account)?;
                self.all(&account.url("/user/repos?limit=50"), &token, "")
                    .await?
            }
        }
        .iter()
        .filter_map(|value| repository(account.kind, value))
        .collect();
        found.sort_by_key(|repository| repository.path.to_lowercase());
        Ok(found)
    }

    pub async fn branches(
        &self,
        account: &HostAccount,
        repository: &str,
    ) -> AppResult<Vec<String>> {
        let (rest, token) = match account.kind {
            HostKind::Github => (
                "/branches?per_page=100",
                self.repository_token(account, repository).await?,
            ),
            HostKind::Gitlab => ("/repository/branches?per_page=100", account_token(account)?),
            HostKind::Gitea => ("/branches?limit=50", account_token(account)?),
        };
        let url = account.repository_url(repository, rest);
        let branches = self.all(&url, &token, "").await?;
        branches.iter().map(|branch| text(branch, "name")).collect()
    }

    pub async fn commit_message(
        &self,
        account: &HostAccount,
        repository: &str,
        commit: &str,
    ) -> AppResult<String> {
        let (path, message) = match account.kind {
            HostKind::Github => ("/commits", "/commit/message"),
            HostKind::Gitlab => ("/repository/commits", "/message"),
            HostKind::Gitea => ("/git/commits", "/commit/message"),
        };
        let token = self.repository_token(account, repository).await?;
        let url = account.repository_url(repository, &format!("{path}/{commit}"));
        let found = self.get(&url, &token).await?;
        let message = found.pointer(message).and_then(Value::as_str);
        message.map(str::to_owned).ok_or_else(unexpected)
    }

    pub async fn login(
        &self,
        account: &HostAccount,
        repository: &str,
    ) -> AppResult<RepositoryLogin> {
        Ok(RepositoryLogin {
            username: match account.kind {
                HostKind::Github => "x-access-token",
                HostKind::Gitlab | HostKind::Gitea => "oauth2",
            },
            token: self.repository_token(account, repository).await?,
        })
    }

    pub(super) async fn repository_token(
        &self,
        account: &HostAccount,
        repository: &str,
    ) -> AppResult<Zeroizing<String>> {
        let app_token = account_token(account)?;
        if matches!(account.auth, HostAuth::Token(_)) {
            return Ok(app_token);
        }
        let url = account.repository_url(repository, "/installation");
        let installation = self.get(&url, &app_token).await?;
        let name = repository.rsplit('/').next().unwrap_or(repository);
        let scope = json!({ "repositories": [name] });
        self.installation_token(account, &installation, &scope)
            .await
    }

    async fn installation_token(
        &self,
        account: &HostAccount,
        installation: &Value,
        scope: &Value,
    ) -> AppResult<Zeroizing<String>> {
        let id = installation
            .get("id")
            .and_then(Value::as_i64)
            .ok_or_else(unexpected)?;
        let url = account.url(&format!("/app/installations/{id}/access_tokens"));
        let app_token = account_token(account)?;
        let created = self.send(Method::POST, &url, &app_token, scope).await?;
        text(&created, "token").map(Zeroizing::new)
    }

    async fn installed_repositories(&self, account: &HostAccount) -> AppResult<Vec<Value>> {
        let app_token = account_token(account)?;
        let url = account.url("/app/installations?per_page=100");
        let mut found = Vec::new();
        for installation in self.all(&url, &app_token, "").await? {
            if !installation.get("suspended_at").is_none_or(Value::is_null) {
                continue;
            }
            let token = self
                .installation_token(account, &installation, &json!({}))
                .await?;
            let url = account.url("/installation/repositories?per_page=100");
            found.extend(self.all(&url, &token, "/repositories").await?);
        }
        Ok(found)
    }
}
