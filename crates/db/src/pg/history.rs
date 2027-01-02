use async_trait::async_trait;
use ferrodock_core::AppResult;
use time::OffsetDateTime;

use super::{PgStore, db_error};
use crate::deployments::LISTED_DEPLOYMENTS;
use crate::history::HistoryRepo;

#[async_trait]
impl HistoryRepo for PgStore {
    async fn trim_deployments(&self, finished_before: OffsetDateTime) -> AppResult<u64> {
        sqlx::query!(
            "DELETE FROM jobs WHERE id IN (
                 SELECT h.job_id FROM (
                     SELECT d.job_id, d.application_id, j.status, j.finished_at,
                         row_number() OVER (
                             PARTITION BY d.application_id ORDER BY d.created_at DESC, d.id DESC
                         ) AS recent,
                         row_number() OVER (
                             PARTITION BY d.application_id, j.status
                             ORDER BY j.finished_at DESC NULLS LAST, d.id DESC
                         ) AS same_status
                     FROM deployments d JOIN jobs j ON j.id = d.job_id
                 ) h
                 LEFT JOIN application_previews p ON p.application_id = h.application_id
                 LEFT JOIN application_deploy_settings s
                     ON s.application_id = COALESCE(p.parent_id, h.application_id)
                 WHERE h.finished_at < $1 AND h.recent > $2
                   AND NOT (h.status = 'succeeded'
                            AND h.same_status <= COALESCE(s.kept_images, 5)))",
            finished_before,
            LISTED_DEPLOYMENTS
        )
        .execute(&self.pool)
        .await
        .map(|done| done.rows_affected())
        .map_err(db_error)
    }

    async fn trim_jobs(&self, finished_before: OffsetDateTime) -> AppResult<u64> {
        sqlx::query!(
            "DELETE FROM jobs j WHERE j.finished_at < $1
               AND NOT EXISTS (SELECT 1 FROM deployments d WHERE d.job_id = j.id)
               AND NOT EXISTS (SELECT 1 FROM cleanup_runs c WHERE c.job_id = j.id)
               AND NOT EXISTS (SELECT 1 FROM scheduled_task_runs t WHERE t.job_id = j.id)",
            finished_before
        )
        .execute(&self.pool)
        .await
        .map(|done| done.rows_affected())
        .map_err(db_error)
    }

    async fn trim_backup_runs(&self, finished_before: OffsetDateTime) -> AppResult<u64> {
        sqlx::query!(
            "DELETE FROM backup_runs WHERE finished_at < $1
               AND NOT (operation = 'backup' AND status = 'succeeded')",
            finished_before
        )
        .execute(&self.pool)
        .await
        .map(|done| done.rows_affected())
        .map_err(db_error)
    }

    async fn trim_audit(&self, created_before: OffsetDateTime) -> AppResult<u64> {
        sqlx::query!(
            "DELETE FROM audit_logs WHERE created_at < $1",
            created_before
        )
        .execute(&self.pool)
        .await
        .map(|done| done.rows_affected())
        .map_err(db_error)
    }
}
