use std::sync::Arc;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::events::{DomainEvent, EventBus};
use ferrodock_core::{AppError, AppResult};
use ferrodock_db::pg::PgStore;
use ferrodock_domain::auth::{
    AuthRepos, AuthService, Principal, SecondFactorInput, SetupInput, SignInInput, SignInOutcome,
};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use totp_rs::{Builder, Secret};
use zeroize::Zeroizing;

const PASSWORD: &str = "a-very-long-password";

struct SilentBus;

impl EventBus for SilentBus {
    fn publish(&self, _event: DomainEvent) {}
}

fn service(pool: PgPool) -> AppResult<AuthService> {
    let store = Arc::new(PgStore::from_pool(pool));
    let repos = AuthRepos {
        identity: store.clone(),
        sessions: store.clone(),
        api_keys: store.clone(),
        audit: store.clone(),
        login_attempts: store.clone(),
        accounts: store.clone(),
        teams: store,
    };
    let auth = AuthService::new(repos, Arc::new(SilentBus), Duration::hours(1));
    Ok(auth.with_secrets(SecretBox::from_key(&[7u8; 32])?))
}

async fn owner(auth: &AuthService) -> AppResult<Principal> {
    let setup = SetupInput {
        email: "owner@example.com".to_owned(),
        name: "Owner".to_owned(),
        password: Zeroizing::new(PASSWORD.to_owned()),
        organization_name: "Acme".to_owned(),
        locale: "en".to_owned(),
        setup_token: None,
        ip_address: None,
        user_agent: None,
    };
    let signed_in = auth.complete_setup(setup).await?;
    auth.authenticate_session(&signed_in.token).await
}

fn password() -> Zeroizing<String> {
    Zeroizing::new(PASSWORD.to_owned())
}

fn code_at(secret: &str, offset_seconds: i64) -> AppResult<String> {
    let bytes = Secret::try_from_base32(secret)
        .ok()
        .map(|secret| secret.as_ref().to_vec())
        .ok_or_else(|| AppError::internal("secret"))?;
    let totp = Builder::new()
        .with_secret(bytes)
        .build()
        .map_err(AppError::internal)?;
    let at = OffsetDateTime::now_utc().unix_timestamp() + offset_seconds;
    Ok(totp
        .generate(u64::try_from(at).unwrap_or_default())
        .to_string())
}

async fn challenge(auth: &AuthService) -> AppResult<Zeroizing<String>> {
    let input = SignInInput {
        email: "owner@example.com".to_owned(),
        password: password(),
        ip_address: Some("198.51.100.7".to_owned()),
        user_agent: None,
    };
    match auth.sign_in(input).await? {
        SignInOutcome::TotpRequired(challenge) => Ok(challenge.token),
        SignInOutcome::Signed(_) => Err(AppError::internal("expected a challenge")),
    }
}

fn second(challenge: &Zeroizing<String>, code: &str) -> SecondFactorInput {
    SecondFactorInput {
        challenge: challenge.clone(),
        code: Zeroizing::new(code.to_owned()),
        ip_address: Some("198.51.100.7".to_owned()),
        user_agent: None,
    }
}

fn reason(result: AppResult<impl Sized>) -> Option<String> {
    result
        .err()
        .and_then(|error| error.params().get("reason").map(ToString::to_string))
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn totp_guards_sign_in_with_replay_and_recovery_rules(pool: PgPool) -> AppResult<()> {
    let auth = service(pool)?;
    let principal = owner(&auth).await?;
    let wrong = Zeroizing::new("not-the-password".to_owned());
    assert!(auth.begin_totp(&principal, wrong, None).await.is_err());
    let enrollment = auth.begin_totp(&principal, password(), None).await?;
    assert!(
        enrollment
            .otpauth_url
            .starts_with("otpauth://totp/FerroDock:owner%40example.com")
    );
    assert!(auth.enable_totp(&principal, "000000", None).await.is_err());
    let now_code = code_at(&enrollment.secret, 0)?;
    let recovery = auth.enable_totp(&principal, &now_code, None).await?;
    assert_eq!(recovery.len(), 10);
    assert!(auth.two_factor_status(&principal).await?.enabled);

    let token = challenge(&auth).await?;
    let replayed = auth.complete_second_factor(second(&token, &now_code)).await;
    assert!(reason(replayed).is_some_and(|r| r.contains("TOTP_INVALID")));
    let next = code_at(&enrollment.secret, 30)?;
    let signed_in = auth.complete_second_factor(second(&token, &next)).await?;
    assert!(auth.authenticate_session(&signed_in.token).await.is_ok());
    let reused_challenge = auth.complete_second_factor(second(&token, &next)).await;
    assert!(reason(reused_challenge).is_some_and(|r| r.contains("CHALLENGE_EXPIRED")));

    let token = challenge(&auth).await?;
    auth.complete_second_factor(second(&token, &recovery[0].to_uppercase()))
        .await?;
    let token = challenge(&auth).await?;
    assert!(
        auth.complete_second_factor(second(&token, &recovery[0]))
            .await
            .is_err()
    );
    assert_eq!(
        auth.two_factor_status(&principal)
            .await?
            .recovery_codes_left,
        9
    );

    auth.disable_totp(&principal, password(), None).await?;
    let input = SignInInput {
        email: "owner@example.com".to_owned(),
        password: password(),
        ip_address: None,
        user_agent: None,
    };
    assert!(matches!(
        auth.sign_in(input).await?,
        SignInOutcome::Signed(_)
    ));
    Ok(())
}
