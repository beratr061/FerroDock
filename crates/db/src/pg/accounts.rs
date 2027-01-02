use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use sqlx::{PgExecutor, Postgres, Transaction};
use time::OffsetDateTime;

use super::{PgStore, db_error};
use crate::AccountRepo;
use crate::accounts::{NewEmail, OpenSessionRecord};

#[async_trait]
impl AccountRepo for PgStore {
    async fn rename(&self, user_id: Id, name: &str) -> AppResult<()> {
        sqlx::query!(
            "UPDATE users SET name = $2, updated_at = now() WHERE id = $1",
            user_id.as_uuid(),
            name
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn change_email(&self, user_id: Id, email: NewEmail) -> AppResult<()> {
        sqlx::query!(
            "UPDATE users SET email = $2, email_normalized = $3, updated_at = now() WHERE id = $1",
            user_id.as_uuid(),
            email.email,
            email.email_normalized
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn replace_password(
        &self,
        user_id: Id,
        password_hash: &str,
        kept_session: Option<Id>,
    ) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        sqlx::query!(
            "UPDATE users SET password_hash = $2, updated_at = now() WHERE id = $1",
            user_id.as_uuid(),
            password_hash
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        end_sessions_except(&mut *tx, user_id, kept_session).await?;
        forget_sign_in_attempts(&mut tx, user_id).await?;
        tx.commit().await.map_err(db_error)
    }

    async fn open_sessions(
        &self,
        user_id: Id,
        now: OffsetDateTime,
    ) -> AppResult<Vec<OpenSessionRecord>> {
        let rows = sqlx::query!(
            "SELECT id, ip_address, user_agent, created_at, last_seen_at FROM sessions
             WHERE user_id = $1 AND expires_at > $2 ORDER BY last_seen_at DESC",
            user_id.as_uuid(),
            now
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|row| OpenSessionRecord {
                id: row.id.into(),
                ip_address: row.ip_address,
                user_agent: row.user_agent,
                created_at: row.created_at,
                last_seen_at: row.last_seen_at,
            })
            .collect())
    }

    async fn end_session(&self, user_id: Id, id: Id) -> AppResult<bool> {
        sqlx::query!(
            "DELETE FROM sessions WHERE id = $1 AND user_id = $2",
            id.as_uuid(),
            user_id.as_uuid()
        )
        .execute(&self.pool)
        .await
        .map(|result| result.rows_affected() == 1)
        .map_err(db_error)
    }

    async fn end_other_sessions(&self, user_id: Id, kept_session: Id) -> AppResult<()> {
        end_sessions_except(&self.pool, user_id, Some(kept_session)).await
    }
}

async fn end_sessions_except(
    executor: impl PgExecutor<'_>,
    user_id: Id,
    kept_session: Option<Id>,
) -> AppResult<()> {
    sqlx::query!(
        "DELETE FROM sessions WHERE user_id = $1 AND id IS DISTINCT FROM $2::uuid",
        user_id.as_uuid(),
        kept_session.map(|id| id.as_uuid())
    )
    .execute(executor)
    .await
    .map(|_| ())
    .map_err(db_error)
}

async fn forget_sign_in_attempts(tx: &mut Transaction<'_, Postgres>, user_id: Id) -> AppResult<()> {
    sqlx::query!(
        "DELETE FROM login_challenges WHERE user_id = $1",
        user_id.as_uuid()
    )
    .execute(&mut **tx)
    .await
    .map_err(db_error)?;
    sqlx::query!(
        "DELETE FROM login_attempts WHERE user_id = $1",
        user_id.as_uuid()
    )
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(db_error)
}
