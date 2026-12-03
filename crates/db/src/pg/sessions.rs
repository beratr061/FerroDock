use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use time::OffsetDateTime;

use super::{PgStore, db_error, two_factor};
use crate::SessionRepo;
use crate::records::{ChallengeRecord, NewChallenge, NewSession, SessionRecord};

#[async_trait]
impl SessionRepo for PgStore {
    async fn create(&self, session: NewSession) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO sessions
             (id, user_id, token_hash, active_organization_id, ip_address, user_agent, expires_at,
              confirmed_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, now())",
            session.id.as_uuid(),
            session.user_id.as_uuid(),
            session.token_hash,
            session.active_organization_id.map(|id| id.as_uuid()),
            session.ip_address,
            session.user_agent,
            session.expires_at
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn find_active(
        &self,
        token_hash: &[u8],
        now: OffsetDateTime,
    ) -> AppResult<Option<SessionRecord>> {
        let row = sqlx::query!(
            "SELECT id, user_id, active_organization_id, expires_at, last_seen_at, confirmed_at
             FROM sessions WHERE token_hash = $1 AND expires_at > $2",
            token_hash,
            now
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(row.map(|r| SessionRecord {
            id: r.id.into(),
            user_id: r.user_id.into(),
            active_organization_id: r.active_organization_id.map(Id::from),
            expires_at: r.expires_at,
            last_seen_at: r.last_seen_at,
            confirmed_at: r.confirmed_at,
        }))
    }

    async fn extend(
        &self,
        id: Id,
        now: OffsetDateTime,
        expires_at: OffsetDateTime,
    ) -> AppResult<()> {
        sqlx::query!(
            "UPDATE sessions SET last_seen_at = $2, expires_at = $3 WHERE id = $1",
            id.as_uuid(),
            now,
            expires_at
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn confirm(&self, id: Id, now: OffsetDateTime) -> AppResult<()> {
        sqlx::query!(
            "UPDATE sessions SET confirmed_at = $2 WHERE id = $1",
            id.as_uuid(),
            now
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn activate(&self, id: Id, organization_id: Id) -> AppResult<()> {
        sqlx::query!(
            "UPDATE sessions SET active_organization_id = $2 WHERE id = $1",
            id.as_uuid(),
            organization_id.as_uuid()
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn delete(&self, id: Id) -> AppResult<()> {
        sqlx::query!("DELETE FROM sessions WHERE id = $1", id.as_uuid())
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(db_error)
    }

    async fn delete_expired(&self, now: OffsetDateTime) -> AppResult<u64> {
        sqlx::query!("DELETE FROM login_challenges WHERE expires_at <= $1", now)
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        sqlx::query!("DELETE FROM sessions WHERE expires_at <= $1", now)
            .execute(&self.pool)
            .await
            .map(|result| result.rows_affected())
            .map_err(db_error)
    }

    async fn create_challenge(&self, challenge: NewChallenge) -> AppResult<()> {
        two_factor::create_challenge(&self.pool, challenge).await
    }

    async fn find_challenge(
        &self,
        token_hash: &[u8],
        now: OffsetDateTime,
    ) -> AppResult<Option<ChallengeRecord>> {
        two_factor::find_challenge(&self.pool, token_hash, now).await
    }

    async fn delete_challenge(&self, id: Id) -> AppResult<()> {
        two_factor::delete_challenge(&self.pool, id).await
    }
}
