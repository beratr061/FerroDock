use ferrodock_core::{AppError, AppResult};
use reqwest::Method;
use serde_json::{Value, json};

use super::http::GitHosts;
use super::operations::unexpected;
use super::{HostAccount, HostKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitState {
    Pending,
    Success,
    Failure,
}

#[derive(Debug)]
pub struct CommitStatus<'a> {
    pub commit: &'a str,
    pub state: CommitState,
    pub context: &'a str,
    pub description: &'a str,
    pub target_url: Option<&'a str>,
}

#[derive(Debug)]
pub struct PullRequestComment<'a> {
    pub number: i64,
    pub id: Option<&'a str>,
    pub body: &'a str,
}

fn state_name(kind: HostKind, state: CommitState) -> &'static str {
    match (kind, state) {
        (HostKind::Gitlab, CommitState::Pending) => "running",
        (_, CommitState::Pending) => "pending",
        (_, CommitState::Success) => "success",
        (HostKind::Gitlab, CommitState::Failure) => "failed",
        (_, CommitState::Failure) => "failure",
    }
}

fn hook_target(hook: &Value) -> Option<&str> {
    hook.pointer("/config/url")
        .or_else(|| hook.get("url"))
        .and_then(Value::as_str)
}

fn hook_request(kind: HostKind, url: &str, secret: &str) -> Value {
    if kind == HostKind::Gitlab {
        return json!({
            "url": url,
            "token": secret,
            "push_events": true,
            "tag_push_events": true,
            "merge_requests_events": true,
            "enable_ssl_verification": true,
        });
    }
    json!({
        "type": "gitea",
        "active": true,
        "events": ["push", "pull_request", "pull_request_sync", "pull_request_label"],
        "config": { "url": url, "content_type": "json", "secret": secret },
    })
}

impl GitHosts {
    pub async fn has_hook(
        &self,
        account: &HostAccount,
        repository: &str,
        url: &str,
    ) -> AppResult<bool> {
        let token = self.repository_token(account, repository).await?;
        let hooks = self
            .all(&account.repository_url(repository, "/hooks"), &token, "")
            .await?;
        Ok(hooks.iter().any(|hook| hook_target(hook) == Some(url)))
    }

    pub async fn add_hook(
        &self,
        account: &HostAccount,
        repository: &str,
        url: &str,
        secret: &str,
    ) -> AppResult<()> {
        let token = self.repository_token(account, repository).await?;
        let address = account.repository_url(repository, "/hooks");
        let request = hook_request(account.kind, url, secret);
        self.send(Method::POST, &address, &token, &request)
            .await
            .map(|_| ())
    }

    pub async fn report_status(
        &self,
        account: &HostAccount,
        repository: &str,
        status: CommitStatus<'_>,
    ) -> AppResult<()> {
        let token = self.repository_token(account, repository).await?;
        let url = account.repository_url(repository, &format!("/statuses/{}", status.commit));
        let mut request = json!({
            "state": state_name(account.kind, status.state),
            "context": status.context,
            "description": status.description,
        });
        if let Some(target) = status.target_url {
            request["target_url"] = target.into();
        }
        self.send(Method::POST, &url, &token, &request)
            .await
            .map(|_| ())
    }

    pub async fn comment(
        &self,
        account: &HostAccount,
        repository: &str,
        comment: PullRequestComment<'_>,
    ) -> AppResult<String> {
        let token = self.repository_token(account, repository).await?;
        let body = json!({ "body": comment.body });
        if let Some(id) = comment.id {
            let (method, path) = edit_path(account.kind, comment.number, id);
            let url = account.repository_url(repository, &path);
            match self.send(method, &url, &token, &body).await {
                Ok(_) => return Ok(id.to_owned()),
                Err(error) if error.code() != "GIT_HOST_NOT_FOUND" => return Err(error),
                Err(_) => {}
            }
        }
        let path = match account.kind {
            HostKind::Gitlab => format!("/merge_requests/{}/notes", comment.number),
            HostKind::Github | HostKind::Gitea => format!("/issues/{}/comments", comment.number),
        };
        let url = account.repository_url(repository, &path);
        let created = self.send(Method::POST, &url, &token, &body).await?;
        comment_id(&created)
    }
}

fn edit_path(kind: HostKind, number: i64, id: &str) -> (Method, String) {
    match kind {
        HostKind::Gitlab => (Method::PUT, format!("/merge_requests/{number}/notes/{id}")),
        HostKind::Github | HostKind::Gitea => (Method::PATCH, format!("/issues/comments/{id}")),
    }
}

fn comment_id(created: &Value) -> Result<String, AppError> {
    created
        .get("id")
        .and_then(Value::as_i64)
        .map(|id| id.to_string())
        .ok_or_else(unexpected)
}
