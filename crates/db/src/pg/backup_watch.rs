use ferrodock_core::{AppError, AppResult};
use sqlx::PgPool;

use super::db_error;
use crate::backups::{BackupTarget, WatchedPolicy};

pub(super) async fn watched(pool: &PgPool) -> AppResult<Vec<WatchedPolicy>> {
    let rows = sqlx::query!(
        "SELECT b.database_id, b.application_id, b.volume, b.schedule, b.updated_at,
         p.organization_id,
         (SELECT max(r.finished_at) FROM backup_runs r
          WHERE r.database_id IS NOT DISTINCT FROM b.database_id
            AND r.application_id IS NOT DISTINCT FROM b.application_id
            AND r.volume IS NOT DISTINCT FROM b.volume
            AND r.operation = 'backup' AND r.status = 'succeeded') AS last_success_at
         FROM backup_policies b
         LEFT JOIN databases d ON d.id = b.database_id
         LEFT JOIN applications a ON a.id = b.application_id
         JOIN environments e ON e.id = COALESCE(d.environment_id, a.environment_id)
         JOIN projects p ON p.id = e.project_id
         WHERE b.enabled"
    )
    .fetch_all(pool)
    .await
    .map_err(db_error)?;
    rows.into_iter()
        .map(|row| {
            let target =
                BackupTarget::from_columns(row.database_id, row.application_id, row.volume)
                    .ok_or_else(|| AppError::internal("backup policy without a target"))?;
            Ok(WatchedPolicy {
                target,
                organization_id: row.organization_id.into(),
                schedule: row.schedule,
                last_success_at: row.last_success_at,
                updated_at: row.updated_at,
            })
        })
        .collect()
}

pub(super) async fn close_abandoned(pool: &PgPool) -> AppResult<u64> {
    sqlx::query!(
        "UPDATE backup_runs r SET status = 'failed', error_code = 'JOB_INTERRUPTED',
         finished_at = now()
         WHERE r.status IN ('queued', 'running') AND r.created_at < now() - interval '5 minutes'
           AND NOT EXISTS (SELECT 1 FROM jobs j WHERE j.payload ->> 'run_id' = r.id::text
                           AND j.status IN ('queued', 'running'))"
    )
    .execute(pool)
    .await
    .map(|closed| closed.rows_affected())
    .map_err(db_error)
}
