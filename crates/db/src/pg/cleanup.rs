use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult, Id};
use time::OffsetDateTime;
use uuid::Uuid;

use super::jobs::insert_job;
use super::{PgStore, db_error};
use crate::cleanup::{
    CleanupRepo, CleanupRunRecord, CleanupScope, CleanupSettings, CleanupTrigger, NewCleanupRun,
};
use crate::jobs::JobStatus;

const HISTORY_LIMIT: i64 = 20;

struct RunRow {
    id: Uuid,
    trigger: String,
    scopes: Vec<String>,
    reclaimed_bytes: Option<i64>,
    status: String,
    error_code: Option<String>,
    created_at: OffsetDateTime,
    finished_at: Option<OffsetDateTime>,
}

fn scopes(names: &[String]) -> Vec<CleanupScope> {
    names
        .iter()
        .filter_map(|name| CleanupScope::parse(name))
        .collect()
}

fn names(scopes: &[CleanupScope]) -> Vec<String> {
    scopes
        .iter()
        .map(|scope| scope.as_str().to_owned())
        .collect()
}

impl From<RunRow> for CleanupRunRecord {
    fn from(row: RunRow) -> Self {
        Self {
            id: row.id.into(),
            trigger: CleanupTrigger::parse(&row.trigger),
            scopes: scopes(&row.scopes),
            reclaimed_bytes: row.reclaimed_bytes,
            status: JobStatus::parse(&row.status),
            error_code: row.error_code,
            created_at: row.created_at,
            finished_at: row.finished_at,
        }
    }
}

#[async_trait]
impl CleanupRepo for PgStore {
    async fn cleanup_settings(&self) -> AppResult<Option<CleanupSettings>> {
        let row = sqlx::query!(
            "SELECT enabled, schedule, timezone, scopes, disk_percent, clean_when_full, next_run_at
             FROM cleanup_settings"
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_error)?;
        row.map(|row| {
            Ok(CleanupSettings {
                enabled: row.enabled,
                schedule: row.schedule,
                timezone: row.timezone,
                scopes: scopes(&row.scopes),
                disk_percent: u8::try_from(row.disk_percent).map_err(AppError::internal)?,
                clean_when_full: row.clean_when_full,
                next_run_at: row.next_run_at,
            })
        })
        .transpose()
    }

    async fn save_cleanup_settings(&self, settings: CleanupSettings) -> AppResult<()> {
        sqlx::query!(
            "INSERT INTO cleanup_settings
             (enabled, schedule, timezone, scopes, disk_percent, clean_when_full, next_run_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (singleton) DO UPDATE SET enabled = $1, schedule = $2, timezone = $3,
             scopes = $4, disk_percent = $5, clean_when_full = $6, next_run_at = $7",
            settings.enabled,
            settings.schedule,
            settings.timezone,
            &names(&settings.scopes),
            i32::from(settings.disk_percent),
            settings.clean_when_full,
            settings.next_run_at
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn advance_cleanup(
        &self,
        expected: OffsetDateTime,
        next: OffsetDateTime,
    ) -> AppResult<bool> {
        sqlx::query!(
            "UPDATE cleanup_settings SET next_run_at = $2 WHERE next_run_at = $1",
            expected,
            next
        )
        .execute(&self.pool)
        .await
        .map(|updated| updated.rows_affected() == 1)
        .map_err(db_error)
    }

    async fn create_cleanup(&self, run: NewCleanupRun) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        let job = insert_job(&mut *tx, run.job).await?;
        sqlx::query!(
            "INSERT INTO cleanup_runs (id, job_id, trigger, scopes) VALUES ($1, $2, $3, $4)",
            run.id.as_uuid(),
            job.id.as_uuid(),
            run.trigger.as_str(),
            &names(&run.scopes)
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        sqlx::query!(
            "DELETE FROM jobs WHERE id IN (
                 SELECT r.job_id FROM cleanup_runs r ORDER BY r.created_at DESC OFFSET $1)",
            HISTORY_LIMIT
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)
    }

    async fn cleanups(&self) -> AppResult<Vec<CleanupRunRecord>> {
        sqlx::query_as!(
            RunRow,
            "SELECT r.id, r.trigger, r.scopes, r.reclaimed_bytes, j.status, j.error_code,
             r.created_at, j.finished_at
             FROM cleanup_runs r JOIN jobs j ON j.id = r.job_id
             ORDER BY r.created_at DESC LIMIT $1",
            HISTORY_LIMIT
        )
        .fetch_all(&self.pool)
        .await
        .map(|rows| rows.into_iter().map(Into::into).collect())
        .map_err(db_error)
    }

    async fn cleanup(&self, id: Id) -> AppResult<Option<CleanupRunRecord>> {
        sqlx::query_as!(
            RunRow,
            "SELECT r.id, r.trigger, r.scopes, r.reclaimed_bytes, j.status, j.error_code,
             r.created_at, j.finished_at
             FROM cleanup_runs r JOIN jobs j ON j.id = r.job_id WHERE r.id = $1",
            id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map(|row| row.map(Into::into))
        .map_err(db_error)
    }

    async fn record_reclaimed(&self, id: Id, bytes: i64) -> AppResult<()> {
        sqlx::query!(
            "UPDATE cleanup_runs SET reclaimed_bytes = $2 WHERE id = $1",
            id.as_uuid(),
            bytes
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn kept_images(&self) -> AppResult<Vec<String>> {
        let rows = sqlx::query!(
            "SELECT k.image_ref, k.image_id FROM (
                 SELECT d.application_id, d.image_ref, d.image_id, row_number() OVER (
                     PARTITION BY d.application_id ORDER BY j.finished_at DESC NULLS LAST, d.id DESC
                 ) AS position
                 FROM deployments d JOIN jobs j ON j.id = d.job_id
                 WHERE j.status = 'succeeded' AND d.image_id IS NOT NULL
             ) k
             LEFT JOIN application_deploy_settings s ON s.application_id = k.application_id
             WHERE k.position <= COALESCE(s.kept_images, 5)"
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .flat_map(|row| [row.image_ref, row.image_id])
            .flatten()
            .collect())
    }
}
