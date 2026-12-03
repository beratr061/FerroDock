use ferrodock_core::crypto::{hex, random_bytes};
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::git_connections::{GitConnectionRecord, GithubAppSetup, NewGitConnection};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use time::{Duration, OffsetDateTime};

use super::access::Credentials;
use super::service::{GitConnectionService, name_taken};
use crate::audit::Actor;
use crate::auth::Role;

pub const HOOK_PATH: &str = "/api/v1/webhooks/git";
const GITHUB: &str = "https://github.com";
const SETTINGS_PATH: &str = "/settings/git";
const SETUP_LIFETIME: Duration = Duration::hours(1);
const MAX_OWNER_LEN: usize = 39;
const MAX_CODE_LEN: usize = 200;

#[derive(Debug, Clone)]
pub struct GithubAppStart {
    pub action: String,
    pub manifest: String,
}

pub(super) fn hook_url(public_url: &str, id: Id) -> String {
    format!("{public_url}{HOOK_PATH}/{id}")
}

fn state_hash(state: &str) -> String {
    hex(&Sha256::digest(state.as_bytes()))
}

fn manifest(public_url: &str, id: Id) -> Value {
    let settings = format!("{public_url}{SETTINGS_PATH}");
    json!({
        "name": format!("FerroDock {}", hex(&random_bytes::<4>())),
        "url": public_url,
        "hook_attributes": { "url": hook_url(public_url, id) },
        "redirect_url": settings,
        "setup_url": settings,
        "public": false,
        "default_permissions": {
            "contents": "read",
            "metadata": "read",
            "pull_requests": "write",
            "statuses": "write",
        },
        "default_events": ["push", "pull_request"],
    })
}

fn registration_url(owner: Option<&str>, state: &str) -> AppResult<String> {
    let owner = owner.map(str::trim).filter(|owner| !owner.is_empty());
    let Some(owner) = owner else {
        return Ok(format!("{GITHUB}/settings/apps/new?state={state}"));
    };
    let valid = owner.len() <= MAX_OWNER_LEN
        && owner
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    if valid {
        Ok(format!(
            "{GITHUB}/organizations/{owner}/settings/apps/new?state={state}"
        ))
    } else {
        Err(AppError::validation("GITHUB_ORGANIZATION_INVALID"))
    }
}

impl GitConnectionService {
    pub async fn begin_github(
        &self,
        actor: Actor<'_>,
        owner: Option<&str>,
    ) -> AppResult<GithubAppStart> {
        actor.principal.require(Role::Admin)?;
        let public_url = self.connections.public_url()?;
        let state = hex(&random_bytes::<32>());
        let action = registration_url(owner, &state)?;
        let connection_id = Id::new();
        let setup = GithubAppSetup {
            connection_id,
            organization_id: actor.principal.organization_id,
            user_id: actor.principal.user_id,
            state_hash: state_hash(&state),
            expires_at: OffsetDateTime::now_utc() + SETUP_LIFETIME,
        };
        self.connections.repo.begin_setup(setup).await?;
        Ok(GithubAppStart {
            action,
            manifest: manifest(public_url, connection_id).to_string(),
        })
    }

    pub async fn complete_github(
        &self,
        actor: Actor<'_>,
        code: &str,
        state: &str,
    ) -> AppResult<GitConnectionRecord> {
        actor.principal.require(Role::Admin)?;
        let organization_id = actor.principal.organization_id;
        let setup = self
            .connections
            .repo
            .take_setup(actor.principal.user_id, &state_hash(state))
            .await?
            .filter(|setup| setup.organization_id == organization_id && code.len() <= MAX_CODE_LEN)
            .ok_or_else(|| AppError::validation("GITHUB_SETUP_EXPIRED"))?;
        let hosts = &self.connections.hosts;
        let app = hosts.create_github_app(GITHUB, code).await?;
        let credentials = Credentials::App {
            app_id: app.app_id,
            private_key: app.private_key.to_string(),
        };
        let connection = NewGitConnection {
            id: setup.connection_id,
            organization_id,
            kind: "github".to_owned(),
            name: app.name,
            base_url: GITHUB.to_owned(),
            app_url: Some(app.html_url).filter(|url| url.starts_with("https://")),
            credentials_enc: self.connections.seal(&credentials)?,
            webhook_secret_enc: self
                .connections
                .secrets
                .encrypt(app.webhook_secret.as_bytes())?,
        };
        let added = self.connections.repo.add_connection(connection).await;
        let record = added.map_err(name_taken)?;
        self.created(actor, &record).await;
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_are_registered_for_the_user_or_an_organization() {
        let url = |owner| registration_url(owner, "abc").ok();
        assert_eq!(
            url(None).as_deref(),
            Some("https://github.com/settings/apps/new?state=abc")
        );
        assert_eq!(
            url(Some("acme-inc")).as_deref(),
            Some("https://github.com/organizations/acme-inc/settings/apps/new?state=abc")
        );
        assert_eq!(url(Some("acme/../x")), None);
    }

    #[test]
    fn the_manifest_asks_only_for_what_is_used() {
        let id = Id::new();
        let manifest = manifest("https://panel.example.com", id);
        assert_eq!(
            manifest["hook_attributes"]["url"],
            format!("https://panel.example.com/api/v1/webhooks/git/{id}")
        );
        assert_eq!(manifest["default_permissions"]["contents"], "read");
        assert_eq!(manifest["public"], false);
    }
}
