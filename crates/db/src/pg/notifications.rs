use std::time::Duration;

use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult, Id};
use serde_json::Value;
use sqlx::postgres::types::PgInterval;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{PgStore, db_error};
use crate::notifications::{ChannelRecord, NotificationRepo};

struct ChannelRow {
    id: Uuid,
    organization_id: Uuid,
    name: String,
    settings: Value,
    secret_enc: Option<String>,
    events: Vec<String>,
    locale: String,
    enabled: bool,
    last_error_code: Option<String>,
    last_sent_at: Option<OffsetDateTime>,
    created_at: OffsetDateTime,
}

impl From<ChannelRow> for ChannelRecord {
    fn from(row: ChannelRow) -> Self {
        Self {
            id: row.id.into(),
            organization_id: row.organization_id.into(),
            name: row.name,
            settings: row.settings,
            secret_enc: row.secret_enc,
            events: row.events,
            locale: row.locale,
            enabled: row.enabled,
            last_error_code: row.last_error_code,
            last_sent_at: row.last_sent_at,
            created_at: row.created_at,
        }
    }
}

#[async_trait]
impl NotificationRepo for PgStore {
    async fn channels(&self, organization_id: Id) -> AppResult<Vec<ChannelRecord>> {
        sqlx::query_as!(
            ChannelRow,
            "SELECT id, organization_id, name, settings, secret_enc, events, locale, enabled,
             last_error_code, last_sent_at, created_at
             FROM notification_channels WHERE organization_id = $1 ORDER BY name",
            organization_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map(|rows| rows.into_iter().map(Into::into).collect())
        .map_err(db_error)
    }

    async fn channel(&self, organization_id: Id, id: Id) -> AppResult<Option<ChannelRecord>> {
        sqlx::query_as!(
            ChannelRow,
            "SELECT id, organization_id, name, settings, secret_enc, events, locale, enabled,
             last_error_code, last_sent_at, created_at
             FROM notification_channels WHERE organization_id = $1 AND id = $2",
            organization_id.as_uuid(),
            id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map(|row| row.map(Into::into))
        .map_err(db_error)
    }

    async fn save_channel(&self, channel: ChannelRecord) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO notification_channels
             (id, organization_id, name, settings, secret_enc, events, locale, enabled)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (id) DO UPDATE SET name = $3, settings = $4, secret_enc = $5,
             events = $6, locale = $7, enabled = $8, last_error_code = NULL
             WHERE notification_channels.organization_id = $2",
            channel.id.as_uuid(),
            channel.organization_id.as_uuid(),
            channel.name,
            channel.settings,
            channel.secret_enc,
            &channel.events,
            channel.locale,
            channel.enabled
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn delete_channel(&self, organization_id: Id, id: Id) -> AppResult<bool> {
        sqlx::query!(
            "DELETE FROM notification_channels WHERE organization_id = $1 AND id = $2",
            organization_id.as_uuid(),
            id.as_uuid()
        )
        .execute(&self.pool)
        .await
        .map(|deleted| deleted.rows_affected() > 0)
        .map_err(db_error)
    }

    async fn subscribers(
        &self,
        organization_id: Option<Id>,
        event: &str,
    ) -> AppResult<Vec<ChannelRecord>> {
        sqlx::query_as!(
            ChannelRow,
            "SELECT id, organization_id, name, settings, secret_enc, events, locale, enabled,
             last_error_code, last_sent_at, created_at
             FROM notification_channels
             WHERE enabled AND $2 = ANY (events) AND ($1::uuid IS NULL OR organization_id = $1)",
            organization_id.map(|id| id.as_uuid()),
            event
        )
        .fetch_all(&self.pool)
        .await
        .map(|rows| rows.into_iter().map(Into::into).collect())
        .map_err(db_error)
    }

    async fn record_delivery(&self, id: Id, error_code: Option<&str>) -> AppResult<()> {
        sqlx::query!(
            "UPDATE notification_channels SET last_error_code = $2,
             last_sent_at = CASE WHEN $2::text IS NULL THEN now() ELSE last_sent_at END
             WHERE id = $1",
            id.as_uuid(),
            error_code
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn claim_throttle(&self, key: &str, every: Duration) -> AppResult<bool> {
        let every = PgInterval::try_from(every).map_err(AppError::internal)?;
        sqlx::query!(
            "DELETE FROM notification_throttles WHERE sent_at < now() - interval '60 days'"
        )
        .execute(&self.pool)
        .await
        .map_err(db_error)?;
        sqlx::query!(
            "INSERT INTO notification_throttles (key) VALUES ($1)
             ON CONFLICT (key) DO UPDATE SET sent_at = now()
             WHERE notification_throttles.sent_at <= now() - $2::interval",
            key,
            every
        )
        .execute(&self.pool)
        .await
        .map(|claimed| claimed.rows_affected() == 1)
        .map_err(db_error)
    }
}
