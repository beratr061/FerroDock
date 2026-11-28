use ferrodock_core::{AppError, AppResult};
use sqlx::PgPool;
use uuid::Uuid;

use super::db_error;
use crate::databases::ResourceLimits;
use crate::runtime_config::{HealthCheckRecord, WorkloadRecord};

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
         health_start_period_seconds
         FROM application_workload WHERE application_id = $1",
        id
    )
    .fetch_optional(pool)
    .await
    .map_err(db_error)?;
    row.map_or_else(|| Ok(WorkloadRecord::default()), WorkloadRecord::try_from)
}

pub(super) async fn save(pool: &PgPool, id: Uuid, workload: WorkloadRecord) -> AppResult<()> {
    let health = workload.health.as_ref();
    let check = health.cloned().unwrap_or(HealthCheckRecord {
        kind: String::new(),
        target: String::new(),
        port: None,
        interval_seconds: 10,
        timeout_seconds: 5,
        retries: 3,
        start_period_seconds: 30,
    });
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
        health.map(|h| h.kind.clone()),
        health.map(|h| h.target.clone()),
        check.port.map(i32::from),
        i32::from(check.interval_seconds),
        i32::from(check.timeout_seconds),
        i32::from(check.retries),
        i32::from(check.start_period_seconds)
    )
    .execute(pool)
    .await
    .map_err(db_error)?;
    Ok(())
}
