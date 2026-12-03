use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use ferrodock_core::{AppError, AppResult};
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, RsaKeyPair, UnparsedPublicKey};
use serde_json::Value;
use zeroize::Zeroizing;

use super::app_token::app_token;
use super::fake_host::{Seen, host};
use super::{
    CommitState, CommitStatus, GitHosts, HostAccount, HostAuth, HostKind, PullRequestComment,
};

const APP_KEY: &str = include_str!("../../testdata/github_app_test_key.txt");

fn github(base_url: String) -> HostAccount {
    HostAccount {
        kind: HostKind::Github,
        base_url,
        auth: HostAuth::App {
            app_id: 42,
            private_key: Zeroizing::new(APP_KEY.to_owned()),
        },
    }
}

fn with_token(kind: HostKind, base_url: String) -> HostAccount {
    HostAccount {
        kind,
        base_url,
        auth: HostAuth::Token(Zeroizing::new("token".to_owned())),
    }
}

async fn requests(seen: &Seen) -> Vec<String> {
    seen.lock()
        .await
        .iter()
        .map(|(request, _)| request.clone())
        .collect()
}

#[test]
fn app_tokens_are_signed_and_short_lived() -> AppResult<()> {
    let token = app_token(42, APP_KEY, 1_000_000)?;
    let invalid = || AppError::validation("TOKEN");
    let (message, signature) = token.rsplit_once('.').ok_or_else(invalid)?;
    let body: String = APP_KEY
        .lines()
        .filter(|line| !line.starts_with("-----"))
        .collect();
    let der = STANDARD.decode(body).map_err(AppError::internal)?;
    let pair = RsaKeyPair::from_der(&der).map_err(|_| invalid())?;
    let public = UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, pair.public().as_ref());
    let signature = URL_SAFE_NO_PAD
        .decode(signature)
        .map_err(AppError::internal)?;
    assert!(public.verify(message.as_bytes(), &signature).is_ok());
    let payload = message.split_once('.').ok_or_else(invalid)?.1;
    let payload = URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(AppError::internal)?;
    let claims: Value = serde_json::from_slice(&payload).map_err(AppError::internal)?;
    assert_eq!(claims["iss"], "42");
    assert_eq!(claims["iat"], 999_940);
    assert_eq!(claims["exp"], 1_000_540);
    assert!(app_token(42, "not a key", 0).is_err());
    Ok(())
}

#[tokio::test]
async fn github_logins_are_limited_to_one_repository() -> AppResult<()> {
    let (url, seen) = host(&[
        (
            "GET /api/v3/repos/acme/web/installation",
            "200 OK",
            r#"{"id":7}"#,
        ),
        (
            "POST /api/v3/app/installations/7/access_tokens",
            "201 Created",
            r#"{"token":"ghs_short"}"#,
        ),
    ])
    .await?;
    let login = GitHosts::new("test")?
        .login(&github(url), "acme/web")
        .await?;
    assert_eq!(login.username, "x-access-token");
    assert_eq!(login.token.as_str(), "ghs_short");
    let seen = seen.lock().await;
    assert_eq!(seen[1].1, r#"{"repositories":["web"]}"#);
    Ok(())
}

#[tokio::test]
async fn repositories_of_every_active_installation_are_listed() -> AppResult<()> {
    let (url, _) = host(&[
        (
            "GET /api/v3/app/installations?per_page=100&page=1",
            "200 OK",
            r#"[{"id":7,"suspended_at":null},{"id":8,"suspended_at":"2026-01-01T00:00:00Z"}]"#,
        ),
        (
            "POST /api/v3/app/installations/7/access_tokens",
            "201 Created",
            r#"{"token":"ghs_short"}"#,
        ),
        (
            "GET /api/v3/installation/repositories?per_page=100&page=1",
            "200 OK",
            r#"{"total_count":2,"repositories":[{"full_name":"acme/web","private":true,"default_branch":"trunk"},{"full_name":"acme/API","private":false,"default_branch":"main"}]}"#,
        ),
    ])
    .await?;
    let found = GitHosts::new("test")?.repositories(&github(url)).await?;
    let paths: Vec<&str> = found.iter().map(|item| item.path.as_str()).collect();
    assert_eq!(paths, ["acme/API", "acme/web"]);
    assert!(found[1].private);
    assert_eq!(found[1].default_branch, "trunk");
    Ok(())
}

#[tokio::test]
async fn comments_are_updated_in_place_and_replaced_when_deleted() -> AppResult<()> {
    let (url, seen) = host(&[
        (
            "PATCH /api/v1/repos/acme/web/issues/comments/5",
            "200 OK",
            r#"{"id":5}"#,
        ),
        (
            "POST /api/v1/repos/acme/web/issues/3/comments",
            "201 Created",
            r#"{"id":9}"#,
        ),
    ])
    .await?;
    let hosts = GitHosts::new("test")?;
    let account = with_token(HostKind::Gitea, url);
    let comment = |id| PullRequestComment {
        number: 3,
        id,
        body: "ready",
    };
    let hosts = &hosts;
    let kept = hosts
        .comment(&account, "acme/web", comment(Some("5")))
        .await?;
    let replaced = hosts
        .comment(&account, "acme/web", comment(Some("6")))
        .await?;
    assert_eq!((kept.as_str(), replaced.as_str()), ("5", "9"));
    assert_eq!(requests(&seen).await.len(), 3);
    Ok(())
}

#[tokio::test]
async fn gitlab_paths_are_encoded_and_states_translated() -> AppResult<()> {
    let (url, seen) = host(&[(
        "POST /api/v4/projects/acme%2Fteam%2Fweb/statuses/abc123",
        "201 Created",
        "{}",
    )])
    .await?;
    let status = CommitStatus {
        commit: "abc123",
        state: CommitState::Failure,
        context: "ferrodock/web",
        description: "Preview failed",
        target_url: None,
    };
    let account = with_token(HostKind::Gitlab, url);
    GitHosts::new("test")?
        .report_status(&account, "acme/team/web", status)
        .await?;
    assert!(seen.lock().await[0].1.contains(r#""state":"failed""#));
    Ok(())
}

#[tokio::test]
async fn refusals_are_named() -> AppResult<()> {
    let (url, _) = host(&[("GET /api/v1/user", "401 Unauthorized", "{}")]).await?;
    let refused = GitHosts::new("test")?
        .verify(&with_token(HostKind::Gitea, url))
        .await;
    assert_eq!(
        refused.err().map(|error| error.code()),
        Some("GIT_HOST_UNAUTHORIZED")
    );
    Ok(())
}

#[tokio::test]
async fn commit_messages_are_read_from_every_kind_of_host() -> AppResult<()> {
    let (url, _) = host(&[
        (
            "GET /api/v4/projects/acme%2Fweb/repository/commits/abc",
            "200 OK",
            r#"{"message":"from gitlab"}"#,
        ),
        (
            "GET /api/v1/repos/acme/web/git/commits/abc",
            "200 OK",
            r#"{"commit":{"message":"from gitea"}}"#,
        ),
    ])
    .await?;
    let hosts = GitHosts::new("test")?;
    for (kind, expected) in [
        (HostKind::Gitlab, "from gitlab"),
        (HostKind::Gitea, "from gitea"),
    ] {
        let account = with_token(kind, url.clone());
        let message = hosts.commit_message(&account, "acme/web", "abc").await?;
        assert_eq!(message, expected);
    }
    Ok(())
}
