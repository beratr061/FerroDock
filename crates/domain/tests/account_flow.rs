mod common;

use std::sync::Arc;

use ferrodock_core::AppResult;
use ferrodock_db::pg::PgStore;
use ferrodock_domain::auth::{
    AuthService, PasswordChange, Principal, SignInInput, SignInOutcome, SignedIn,
};
use sqlx::PgPool;
use time::Duration;
use zeroize::Zeroizing;

use common::{SilentBus, auth_repos, sign_up_owner};

const OLD: &str = "a-very-long-password";
const NEW: &str = "another-long-password";

async fn panel(pool: PgPool) -> AppResult<(AuthService, Principal)> {
    let store = Arc::new(PgStore::from_pool(pool));
    let principal = sign_up_owner(&store).await?;
    let auth = AuthService::new(auth_repos(&store), Arc::new(SilentBus), Duration::hours(1));
    Ok((auth.with_secrets(common::secrets()?), principal))
}

fn secret(value: &str) -> Zeroizing<String> {
    Zeroizing::new(value.to_owned())
}

async fn sign_in(auth: &AuthService, email: &str, password: &str) -> AppResult<Option<SignedIn>> {
    let input = SignInInput {
        email: email.to_owned(),
        password: secret(password),
        ip_address: None,
        user_agent: Some("phone".to_owned()),
    };
    match auth.sign_in(input).await? {
        SignInOutcome::Signed(signed_in) => Ok(Some(signed_in)),
        SignInOutcome::TotpRequired(_) => Ok(None),
    }
}

fn code<T>(result: AppResult<T>) -> Option<String> {
    result.err().map(|error| error.code().to_owned())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn a_new_password_signs_out_every_other_session(pool: PgPool) -> AppResult<()> {
    let (auth, owner) = panel(pool).await?;
    let other = sign_in(&auth, "owner@example.com", OLD).await?;
    assert_eq!(auth.open_sessions(&owner).await?.len(), 2);

    let wrong = PasswordChange {
        current: secret("not-the-password"),
        new: secret(NEW),
    };
    assert!(auth.change_password(&owner, wrong, None).await.is_err());
    let weak = PasswordChange {
        current: secret(OLD),
        new: secret("short"),
    };
    let refused = code(auth.change_password(&owner, weak, None).await);
    assert_eq!(refused.as_deref(), Some("PASSWORD_TOO_SHORT"));
    assert_eq!(auth.open_sessions(&owner).await?.len(), 2);

    let change = PasswordChange {
        current: secret(OLD),
        new: secret(NEW),
    };
    auth.change_password(&owner, change, None).await?;
    let left = auth.open_sessions(&owner).await?;
    assert!(left.len() == 1 && left.iter().all(|session| session.current));
    if let Some(signed_in) = other {
        assert!(auth.authenticate_session(&signed_in.token).await.is_err());
    }
    assert!(sign_in(&auth, "owner@example.com", OLD).await.is_err());
    assert!(sign_in(&auth, "owner@example.com", NEW).await?.is_some());
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn the_email_changes_only_with_the_password(pool: PgPool) -> AppResult<()> {
    let (auth, owner) = panel(pool.clone()).await?;
    sqlx::query(
        "INSERT INTO users (id, email, email_normalized, name, password_hash)
         VALUES (gen_random_uuid(), 'taken@example.com', 'taken@example.com', 'T', 'x')",
    )
    .execute(&pool)
    .await
    .map_err(ferrodock_core::AppError::internal)?;

    let wrong = ("new@example.com", secret("not-the-password"));
    assert!(auth.change_email(&owner, wrong, None).await.is_err());
    let taken = ("Taken@Example.com", secret(OLD));
    let refused = code(auth.change_email(&owner, taken, None).await);
    assert_eq!(refused.as_deref(), Some("EMAIL_IN_USE"));

    let change = (" New@Example.com ", secret(OLD));
    let user = auth.change_email(&owner, change, None).await?;
    assert_eq!(user.email, "New@Example.com");
    assert!(sign_in(&auth, "owner@example.com", OLD).await.is_err());
    assert!(sign_in(&auth, "new@example.com", OLD).await?.is_some());
    let renamed = auth.rename_account(&owner, "  Ada ", None).await?;
    assert_eq!(renamed.name, "Ada");
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn sessions_end_only_for_their_owner(pool: PgPool) -> AppResult<()> {
    let (auth, owner) = panel(pool).await?;
    sign_in(&auth, "owner@example.com", OLD).await?;
    sign_in(&auth, "owner@example.com", OLD).await?;
    let sessions = auth.open_sessions(&owner).await?;
    let Some(other) = sessions.iter().find(|session| !session.current) else {
        return Err(ferrodock_core::AppError::internal("no other session"));
    };
    let mut stranger = owner.clone();
    stranger.user_id = ferrodock_core::Id::new();
    let refused = code(auth.end_session(&stranger, other.record.id, None).await);
    assert_eq!(refused.as_deref(), Some("SESSION_NOT_FOUND"));

    auth.end_session(&owner, other.record.id, None).await?;
    assert_eq!(auth.open_sessions(&owner).await?.len(), 2);
    auth.end_other_sessions(&owner, None).await?;
    assert_eq!(auth.open_sessions(&owner).await?.len(), 1);

    let mut api_key = owner.clone();
    api_key.session_id = None;
    assert!(auth.open_sessions(&api_key).await.is_err());
    assert!(auth.rename_account(&api_key, "Key", None).await.is_err());
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn a_reset_gives_a_new_password_and_can_drop_two_factor(pool: PgPool) -> AppResult<()> {
    let (auth, owner) = panel(pool.clone()).await?;
    auth.begin_totp(&owner, secret(OLD), None).await?;
    sqlx::query("UPDATE users SET totp_enabled = true")
        .execute(&pool)
        .await
        .map_err(ferrodock_core::AppError::internal)?;
    let missing = code(auth.reset_password("nobody@example.com", false).await);
    assert_eq!(missing.as_deref(), Some("USER_NOT_FOUND"));

    let first = auth.reset_password("owner@example.com", false).await?;
    assert!(auth.open_sessions(&owner).await?.is_empty());
    assert!(sign_in(&auth, "owner@example.com", &first).await?.is_none());
    let second = auth.reset_password("Owner@Example.com", true).await?;
    assert!(
        sign_in(&auth, "owner@example.com", &second)
            .await?
            .is_some()
    );
    assert!(sign_in(&auth, "owner@example.com", &first).await.is_err());
    Ok(())
}
