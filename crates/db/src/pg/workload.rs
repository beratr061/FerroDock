use ferrodock_core::{AppError, AppResult};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::db_error;
use crate::databases::ResourceLimits;
use crate::runtime_config::{ContainerOptions, HealthCheckRecord, WorkloadRecord};

struct WorkloadRow {
    memory_limit_mb: Option<i32>,
    cpu_limit_millis: Option<i32>,
    stop_grace_seconds: i32,
    health_kind: Option<String>,
    health_target: Option<String>,
    health_port: Option<i32>,
    health_interval_seconds: i32,
    health_timeout_seconds: i32,
    health_retries: i32,
    health_start_period_seconds: i32,
    run_init: bool,
    gpus: bool,
    shm_size_mb: Option<i32>,
    nofile_limit: Option<i32>,
    extra_hosts: Vec<String>,
    cap_add: Vec<String>,
    cap_drop: Vec<String>,
}

fn narrow<T: TryFrom<i32>>(value: i32) -> AppResult<T> {
    T::try_from(value).map_err(|_| AppError::internal("workload value out of range"))
}

fn optional<T: TryFrom<i32>>(value: Option<i32>) -> AppResult<Option<T>> {
    value.map(narrow).transpose()
}

fn health(row: &WorkloadRow) -> AppResult<Option<HealthCheckRecord>> {
    let (Some(kind), Some(target)) = (row.health_kind.clone(), row.health_target.clone()) else {
        return Ok(None);
    };
    Ok(Some(HealthCheckRecord {
        kind,
        target,
        port: optional(row.health_port)?,
        interval_seconds: narrow(row.health_interval_seconds)?,
        timeout_seconds: narrow(row.health_timeout_seconds)?,
        retries: narrow(row.health_retries)?,
        start_period_seconds: narrow(row.health_start_period_seconds)?,
    }))
}

impl TryFrom<WorkloadRow> for WorkloadRecord {
    type Error = AppError;

    fn try_from(row: WorkloadRow) -> AppResult<Self> {
        Ok(Self {
            limits: ResourceLimits {
                memory_mb: optional(row.memory_limit_mb)?,
                cpu_millis: optional(row.cpu_limit_millis)?,
            },
            stop_grace_seconds: narrow(row.stop_grace_seconds)?,
            health: health(&row)?,
            options: ContainerOptions {
                run_init: row.run_init,
                gpus: row.gpus,
                shm_size_mb: optional(row.shm_size_mb)?,
                nofile_limit: optional(row.nofile_limit)?,
                extra_hosts: row.extra_hosts,
                cap_add: row.cap_add,
                cap_drop: row.cap_drop,
            },
        })
    }
}

fn wide(value: Option<u32>) -> AppResult<Option<i32>> {
    value
        .map(i32::try_from)
        .transpose()
        .map_err(AppError::internal)
}

pub(super) async fn load(pool: &PgPool, id: Uuid) -> AppResult<WorkloadRecord> {
    let row = sqlx::query_as!(
        WorkloadRow,
        "SELECT memory_limit_mb, cpu_limit_millis, stop_grace_seconds, health_kind, health_target,
         health_port, health_interval_seconds, health_timeout_seconds, health_retries,
         health_start_period_seconds, run_init, gpus, shm_size_mb, nofile_limit, extra_hosts,
         cap_add, cap_drop
         FROM application_workload WHERE application_id = $1",
        id
    )
    .fetch_optional(pool)
    .await
    .map_err(db_error)?;
    row.map_or_else(|| Ok(WorkloadRecord::default()), WorkloadRecord::try_from)
}

async fn save_limits_and_health(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    workload: &WorkloadRecord,
) -> AppResult<()> {
    let health = workload.health.as_ref();
    let seconds = |pick: fn(&HealthCheckRecord) -> u16, default: i32| {
        health.map_or(default, |check| i32::from(pick(check)))
    };
    sqlx::query!(
        "INSERT INTO application_workload (application_id, memory_limit_mb, cpu_limit_millis,
         stop_grace_seconds, health_kind, health_target, health_port, health_interval_seconds,
         health_timeout_seconds, health_retries, health_start_period_seconds)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         ON CONFLICT (application_id) DO UPDATE SET memory_limit_mb = $2, cpu_limit_millis = $3,
         stop_grace_seconds = $4, health_kind = $5, health_target = $6, health_port = $7,
         health_interval_seconds = $8, health_timeout_seconds = $9, health_retries = $10,
         health_start_period_seconds = $11",
        id,
        wide(workload.limits.memory_mb)?,
        wide(workload.limits.cpu_millis)?,
        i32::from(workload.stop_grace_seconds),
        health.map(|check| check.kind.as_str()),
        health.map(|check| check.target.as_str()),
        health.and_then(|check| check.port).map(i32::from),
        seconds(|check| check.interval_seconds, 10),
        seconds(|check| check.timeout_seconds, 5),
        seconds(|check| check.retries, 3),
        seconds(|check| check.start_period_seconds, 30)
    )
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(db_error)
}

async fn save_options(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    options: &ContainerOptions,
) -> AppResult<()> {
    sqlx::query!(
        "UPDATE application_workload SET run_init = $2, gpus = $3, shm_size_mb = $4,
         nofile_limit = $5, extra_hosts = $6, cap_add = $7, cap_drop = $8
         WHERE application_id = $1",
        id,
        options.run_init,
        options.gpus,
        wide(options.shm_size_mb)?,
        wide(options.nofile_limit)?,
        &options.extra_hosts,
        &options.cap_add,
        &options.cap_drop
    )
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(db_error)
}

pub(super) async fn save(pool: &PgPool, id: Uuid, workload: WorkloadRecord) -> AppResult<()> {
    let mut tx = pool.begin().await.map_err(db_error)?;
    save_limits_and_health(&mut tx, id, &workload).await?;
    save_options(&mut tx, id, &workload.options).await?;
    tx.commit().await.map_err(db_error)
}
