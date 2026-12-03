use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult, Id};
use sqlx::postgres::types::PgInterval;
use time::{Duration, OffsetDateTime};

use super::{PgStore, db_error};
use crate::monitoring::{MonitoringRepo, MonitoringSettings, Reading};

fn percent(value: Option<i32>) -> AppResult<Option<u8>> {
    value
        .map(u8::try_from)
        .transpose()
        .map_err(AppError::internal)
}

fn interval(step: Duration) -> PgInterval {
    PgInterval {
        months: 0,
        days: 0,
        microseconds: step.whole_seconds() * 1_000_000,
    }
}

#[async_trait]
impl MonitoringRepo for PgStore {
    async fn monitoring_settings(
        &self,
        server_id: Option<Id>,
    ) -> AppResult<Option<MonitoringSettings>> {
        let row = sqlx::query!(
            "SELECT enabled, cpu_percent, memory_percent, disk_percent FROM monitoring_settings
             WHERE server_id IS NOT DISTINCT FROM $1",
            server_id.map(|id| id.as_uuid())
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(|row| {
            Ok(MonitoringSettings {
                enabled: row.enabled,
                cpu_percent: percent(row.cpu_percent)?,
                memory_percent: percent(row.memory_percent)?,
                disk_percent: percent(row.disk_percent)?,
            })
        })
        .transpose()
    }

    async fn save_monitoring_settings(
        &self,
        server_id: Option<Id>,
        settings: MonitoringSettings,
    ) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO monitoring_settings
             (server_id, enabled, cpu_percent, memory_percent, disk_percent)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (server_id) DO UPDATE SET enabled = $2, cpu_percent = $3,
             memory_percent = $4, disk_percent = $5",
            server_id.map(|id| id.as_uuid()),
            settings.enabled,
            settings.cpu_percent.map(i32::from),
            settings.memory_percent.map(i32::from),
            settings.disk_percent.map(i32::from)
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn record_reading(&self, server_id: Option<Id>, reading: Reading) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO server_readings (server_id, taken_at, cpu_percent, memory_used,
             memory_total, disk_used, disk_total, received_per_second, sent_per_second)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
            server_id.map(|id| id.as_uuid()),
            reading.taken_at,
            reading.cpu_percent,
            reading.memory_used,
            reading.memory_total,
            reading.disk_used,
            reading.disk_total,
            reading.received_per_second,
            reading.sent_per_second
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn readings(
        &self,
        server_id: Option<Id>,
        since: OffsetDateTime,
        step: Duration,
    ) -> AppResult<Vec<Reading>> {
        sqlx::query_as!(
            Reading,
            "SELECT date_bin($3, taken_at, 'epoch') AS \"taken_at!\",
             avg(cpu_percent)::real AS \"cpu_percent!\",
             avg(memory_used)::bigint AS \"memory_used!\",
             max(memory_total) AS \"memory_total!\",
             max(disk_used) AS \"disk_used!\",
             max(disk_total) AS \"disk_total!\",
             avg(received_per_second)::bigint AS received_per_second,
             avg(sent_per_second)::bigint AS sent_per_second
             FROM server_readings
             WHERE server_id IS NOT DISTINCT FROM $1 AND taken_at >= $2
             GROUP BY 1 ORDER BY 1",
            server_id.map(|id| id.as_uuid()),
            since,
            interval(step)
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)
    }

    async fn forget_readings(&self, before: OffsetDateTime) -> AppResult<()> {
        sqlx::query!("DELETE FROM server_readings WHERE taken_at < $1", before)
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(db_error)
    }
}
