use std::io::Write;
use std::sync::Arc;

use ferrodock_core::config::AppConfig;
use ferrodock_core::{AppError, AppResult};
use ferrodock_db::pg::PgStore;
use ferrodock_domain::auth::{AuthRepos, AuthService};
use ferrodock_engine::deploy::DeployContext;
use time::Duration;

use crate::{notifications, wiring};

fn repos(store: &PgStore) -> AuthRepos {
    let shared = Arc::new(store.clone());
    AuthRepos {
        identity: shared.clone(),
        accounts: shared.clone(),
        sessions: shared.clone(),
        api_keys: shared.clone(),
        audit: shared.clone(),
        login_attempts: shared.clone(),
        teams: shared,
    }
}

pub fn service(config: &AppConfig, store: &PgStore, deploy: &DeployContext) -> AuthService {
    let session_ttl = Duration::hours(i64::from(config.session_ttl_hours));
    AuthService::new(repos(store), deploy.events.clone(), session_ttl)
        .with_setup_token(config.setup_token.clone())
        .with_secrets(deploy.secrets.clone())
}

pub async fn reset_password(
    config: &AppConfig,
    email: &str,
    disable_two_factor: bool,
) -> AppResult<()> {
    let store = wiring::connect(config).await?;
    let (events, _notices) = notifications::event_bus();
    let session_ttl = Duration::hours(i64::from(config.session_ttl_hours));
    let auth = AuthService::new(repos(&store), events, session_ttl);
    let password = auth.reset_password(email, disable_two_factor).await?;
    store.close().await;
    writeln!(
        std::io::stdout().lock(),
        "New password: {}\nEvery session of this account was signed out. Change the password under Settings → Account.",
        password.as_str()
    )
    .map_err(AppError::internal)
}
