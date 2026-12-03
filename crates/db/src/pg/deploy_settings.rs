use ferrodock_core::{AppError, AppResult, Id};
use sqlx::PgPool;

use super::db_error;
use crate::deployments::{DeploySettings, DeployTrigger};

fn trigger(kind: &str, pattern: Option<String>) -> DeployTrigger {
    match (kind, pattern) {
        ("tag", Some(pattern)) => DeployTrigger::Tag(pattern),
        ("manual", _) => DeployTrigger::Manual,
        _ => DeployTrigger::Push,
    }
}

fn trigger_columns(trigger: &DeployTrigger) -> (&'static str, Option<&str>) {
    match trigger {
        DeployTrigger::Push => ("push", None),
        DeployTrigger::Tag(pattern) => ("tag", Some(pattern)),
        DeployTrigger::Manual => ("manual", None),
    }
}

pub(super) async fn load(pool: &PgPool, id: Id) -> AppResult<DeploySettings> {
    let row = sqlx::query!(
        "SELECT watch_paths, pre_deploy_command, post_deploy_command, drain_seconds, kept_images,
         trigger_on, tag_pattern
         FROM application_deploy_settings WHERE application_id = $1",
        id.as_uuid()
    )
    .fetch_optional(pool)
    .await
    .map_err(db_error)?;
    row.map_or_else(
        || Ok(DeploySettings::default()),
        |row| {
            Ok(DeploySettings {
                watch_paths: row.watch_paths,
                pre_deploy_command: row.pre_deploy_command,
                post_deploy_command: row.post_deploy_command,
                drain_seconds: u16::try_from(row.drain_seconds).map_err(AppError::internal)?,
                kept_images: u8::try_from(row.kept_images).map_err(AppError::internal)?,
                trigger: trigger(&row.trigger_on, row.tag_pattern),
            })
        },
    )
}

pub(super) async fn save(pool: &PgPool, id: Id, settings: DeploySettings) -> AppResult<()> {
    let (trigger_on, tag_pattern) = trigger_columns(&settings.trigger);
    sqlx::query!(
        "INSERT INTO application_deploy_settings
         (application_id, watch_paths, pre_deploy_command, post_deploy_command, drain_seconds,
          kept_images, trigger_on, tag_pattern)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (application_id) DO UPDATE SET watch_paths = $2, pre_deploy_command = $3,
         post_deploy_command = $4, drain_seconds = $5, kept_images = $6,
         trigger_on = $7, tag_pattern = $8",
        id.as_uuid(),
        &settings.watch_paths,
        settings.pre_deploy_command,
        settings.post_deploy_command,
        i32::from(settings.drain_seconds),
        i32::from(settings.kept_images),
        trigger_on,
        tag_pattern
    )
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(db_error)
}
