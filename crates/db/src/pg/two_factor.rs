use ferrodock_core::{AppResult, Id};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use super::db_error;
use crate::records::{ChallengeRecord, NewChallenge, TotpState};

pub(super) async fn totp_state(pool: &PgPool, user_id: Id) -> AppResult<TotpState> {
    let row = sqlx::query_as!(
        TotpState,
        "SELECT totp_secret_enc AS secret_enc, totp_enabled AS enabled FROM users WHERE id = $1",
        user_id.as_uuid()
    )
    .fetch_optional(pool)
    .await
    .map_err(db_error)?;
    Ok(row.unwrap_or_default())
}

pub(super) async fn set_totp_secret(
    pool: &PgPool,
    user_id: Id,
    secret_enc: Option<&str>,
) -> AppResult<()> {
    let mut tx = pool.begin().await.map_err(db_error)?;
    sqlx::query!(
        "UPDATE users SET totp_secret_enc = $2, totp_enabled = false, totp_last_step = NULL,
         updated_at = now() WHERE id = $1",
        user_id.as_uuid(),
        secret_enc
    )
    .execute(&mut *tx)
    .await
    .map_err(db_error)?;
    sqlx::query!(
        "DELETE FROM user_recovery_codes WHERE user_id = $1",
        user_id.as_uuid()
    )
    .execute(&mut *tx)
    .await
    .map_err(db_error)?;
    tx.commit().await.map_err(db_error)
}

pub(super) async fn enable_totp(
    pool: &PgPool,
    user_id: Id,
    recovery_hashes: Vec<Vec<u8>>,
) -> AppResult<()> {
    let mut tx = pool.begin().await.map_err(db_error)?;
    sqlx::query!(
        "UPDATE users SET totp_enabled = true, updated_at = now()
         WHERE id = $1 AND totp_secret_enc IS NOT NULL",
        user_id.as_uuid()
    )
    .execute(&mut *tx)
    .await
    .map_err(db_error)?;
    sqlx::query!(
        "INSERT INTO user_recovery_codes (user_id, code_hash) SELECT $1, unnest($2::bytea[])",
        user_id.as_uuid(),
        &recovery_hashes
    )
    .execute(&mut *tx)
    .await
    .map_err(db_error)?;
    tx.commit().await.map_err(db_error)
}

pub(super) async fn accept_totp_step(pool: &PgPool, user_id: Id, step: i64) -> AppResult<bool> {
    sqlx::query!(
        "UPDATE users SET totp_last_step = $2
         WHERE id = $1 AND (totp_last_step IS NULL OR totp_last_step < $2)",
        user_id.as_uuid(),
        step
    )
    .execute(pool)
    .await
    .map(|result| result.rows_affected() == 1)
    .map_err(db_error)
}

pub(super) async fn use_recovery_code(pool: &PgPool, user_id: Id, hash: &[u8]) -> AppResult<bool> {
    sqlx::query!(
        "UPDATE user_recovery_codes SET used_at = now()
         WHERE user_id = $1 AND code_hash = $2 AND used_at IS NULL",
        user_id.as_uuid(),
        hash
    )
    .execute(pool)
    .await
    .map(|result| result.rows_affected() == 1)
    .map_err(db_error)
}

pub(super) async fn recovery_codes_left(pool: &PgPool, user_id: Id) -> AppResult<i64> {
    sqlx::query_scalar!(
        "SELECT count(*) AS \"left!\" FROM user_recovery_codes WHERE user_id = $1 AND used_at IS NULL",
        user_id.as_uuid()
    )
    .fetch_one(pool)
    .await
    .map_err(db_error)
}

pub(super) async fn create_challenge(pool: &PgPool, challenge: NewChallenge) -> AppResult<()> {
    sqlx::query!(
        "INSERT INTO login_challenges
         (id, token_hash, user_id, organization_id, ip_address, user_agent, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        challenge.id.as_uuid(),
        challenge.token_hash,
        challenge.user_id.as_uuid(),
        challenge.organization_id.as_uuid(),
        challenge.ip_address,
        challenge.user_agent,
        challenge.expires_at
    )
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(db_error)
}

struct ChallengeRow {
    id: Uuid,
    user_id: Uuid,
    organization_id: Uuid,
    ip_address: Option<String>,
    user_agent: Option<String>,
}

pub(super) async fn find_challenge(
    pool: &PgPool,
    token_hash: &[u8],
    now: OffsetDateTime,
) -> AppResult<Option<ChallengeRecord>> {
    let row = sqlx::query_as!(
        ChallengeRow,
        "SELECT id, user_id, organization_id, ip_address, user_agent FROM login_challenges
         WHERE token_hash = $1 AND expires_at > $2",
        token_hash,
        now
    )
    .fetch_optional(pool)
    .await
    .map_err(db_error)?;
    Ok(row.map(|row| ChallengeRecord {
        id: row.id.into(),
        user_id: row.user_id.into(),
        organization_id: row.organization_id.into(),
        ip_address: row.ip_address,
        user_agent: row.user_agent,
    }))
}

pub(super) async fn delete_challenge(pool: &PgPool, id: Id) -> AppResult<()> {
    sqlx::query!("DELETE FROM login_challenges WHERE id = $1", id.as_uuid())
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(db_error)
}
