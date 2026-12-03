use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use sqlx::PgConnection;
use uuid::Uuid;

use super::application_writes::insert_application;
use super::{PgStore, db_error};
use crate::applications::{ApplicationRecord, NewApplication};
use crate::organizing::{OrganizingRepo, TaggedApplication};

async fn copy_runtime(connection: &mut PgConnection, from: Uuid, to: Uuid) -> AppResult<()> {
    sqlx::query!(
        "INSERT INTO application_mounts (application_id, target, kind, source, read_only)
         SELECT $2, target, kind, source, read_only FROM application_mounts WHERE application_id = $1",
        from,
        to
    )
    .execute(&mut *connection)
    .await
    .map_err(db_error)?;
    sqlx::query!(
        "INSERT INTO application_files (application_id, path, content_enc, size_bytes)
         SELECT $2, path, content_enc, size_bytes FROM application_files WHERE application_id = $1",
        from,
        to
    )
    .execute(&mut *connection)
    .await
    .map_err(db_error)?;
    sqlx::query!(
        "INSERT INTO application_workload (application_id, memory_limit_mb, cpu_limit_millis,
            stop_grace_seconds, health_kind, health_target, health_port, health_interval_seconds,
            health_timeout_seconds, health_retries, health_start_period_seconds, run_init, gpus,
            shm_size_mb, nofile_limit, extra_hosts, cap_add, cap_drop)
         SELECT $2, memory_limit_mb, cpu_limit_millis,
            stop_grace_seconds, health_kind, health_target, health_port, health_interval_seconds,
            health_timeout_seconds, health_retries, health_start_period_seconds, run_init, gpus,
            shm_size_mb, nofile_limit, extra_hosts, cap_add, cap_drop
         FROM application_workload WHERE application_id = $1",
        from,
        to
    )
    .execute(connection)
    .await
    .map(|_| ())
    .map_err(db_error)
}

async fn copy_delivery(connection: &mut PgConnection, from: Uuid, to: Uuid) -> AppResult<()> {
    sqlx::query!(
        "INSERT INTO application_variables (application_id, key, value_enc, secret, scope, preview)
         SELECT $2, key, value_enc, secret, scope, preview FROM application_variables
         WHERE application_id = $1",
        from,
        to
    )
    .execute(&mut *connection)
    .await
    .map_err(db_error)?;
    sqlx::query!(
        "INSERT INTO application_git_credentials (application_id, username, token_enc)
         SELECT $2, username, token_enc FROM application_git_credentials WHERE application_id = $1",
        from,
        to
    )
    .execute(&mut *connection)
    .await
    .map_err(db_error)?;
    sqlx::query!(
        "INSERT INTO application_deploy_settings (application_id, watch_paths, pre_deploy_command,
            post_deploy_command, drain_seconds, kept_images, trigger_on, tag_pattern)
         SELECT $2, watch_paths, pre_deploy_command, post_deploy_command, drain_seconds,
            kept_images, trigger_on, tag_pattern
         FROM application_deploy_settings WHERE application_id = $1",
        from,
        to
    )
    .execute(connection)
    .await
    .map(|_| ())
    .map_err(db_error)
}

async fn copy_extras(connection: &mut PgConnection, from: Uuid, to: Uuid) -> AppResult<()> {
    sqlx::query!(
        "INSERT INTO scheduled_tasks (id, application_id, name, command, service, schedule,
            timezone, timeout_seconds, enabled, next_run_at)
         SELECT gen_random_uuid(), $2, name, command, service, schedule,
            timezone, timeout_seconds, false, next_run_at
         FROM scheduled_tasks WHERE application_id = $1",
        from,
        to
    )
    .execute(&mut *connection)
    .await
    .map_err(db_error)?;
    sqlx::query!(
        "INSERT INTO application_tags (application_id, name)
         SELECT $2, name FROM application_tags WHERE application_id = $1",
        from,
        to
    )
    .execute(connection)
    .await
    .map(|_| ())
    .map_err(db_error)
}

#[async_trait]
impl OrganizingRepo for PgStore {
    async fn clone_application(
        &self,
        source: Id,
        copy: NewApplication,
    ) -> AppResult<ApplicationRecord> {
        let (from, to) = (source.as_uuid(), copy.id.as_uuid());
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        insert_application(&mut tx, &copy).await?;
        copy_runtime(&mut tx, from, to).await?;
        copy_delivery(&mut tx, from, to).await?;
        copy_extras(&mut tx, from, to).await?;
        tx.commit().await.map_err(db_error)?;
        self.load(copy.id).await
    }

    async fn move_application(&self, id: Id, environment_id: Id) -> AppResult<()> {
        sqlx::query!(
            "UPDATE applications SET environment_id = $2, updated_at = now()
             WHERE id = $1 OR preview_of = $1",
            id.as_uuid(),
            environment_id.as_uuid()
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn move_database(&self, id: Id, environment_id: Id) -> AppResult<()> {
        sqlx::query!(
            "UPDATE databases SET environment_id = $2, updated_at = now() WHERE id = $1",
            id.as_uuid(),
            environment_id.as_uuid()
        )
        .execute(&self.pool)
        .await
        .map(|_| ())
        .map_err(db_error)
    }

    async fn tagged(&self, organization_id: Id) -> AppResult<Vec<TaggedApplication>> {
        let rows = sqlx::query!(
            "SELECT t.name, t.application_id, e.project_id FROM application_tags t
             JOIN applications a ON a.id = t.application_id
             JOIN environments e ON e.id = a.environment_id
             JOIN projects p ON p.id = e.project_id
             WHERE p.organization_id = $1 ORDER BY t.name, lower(a.name)",
            organization_id.as_uuid()
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        Ok(rows
            .into_iter()
            .map(|row| TaggedApplication {
                tag: row.name,
                application_id: row.application_id.into(),
                project_id: row.project_id.into(),
            })
            .collect())
    }

    async fn set_tags(&self, application_id: Id, tags: &[String]) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        sqlx::query!(
            "DELETE FROM application_tags WHERE application_id = $1",
            application_id.as_uuid()
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        sqlx::query!(
            "INSERT INTO application_tags (application_id, name)
             SELECT $1, name FROM unnest($2::text[]) AS name",
            application_id.as_uuid(),
            tags
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)
    }
}
