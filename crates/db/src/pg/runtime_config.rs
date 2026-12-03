use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult, Id};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::{PgStore, db_error};
use super::{application_files, workload};
use crate::runtime_config::{
    FileRecord, MountRecord, NewFile, PortRecord, RuntimeConfigRecord, RuntimeConfigRepo,
    WorkloadRecord,
};

struct PortRow {
    published_port: i32,
    target_port: i32,
    protocol: String,
}

fn port(row: PortRow) -> AppResult<PortRecord> {
    Ok(PortRecord {
        published: u16::try_from(row.published_port).map_err(AppError::internal)?,
        target: u16::try_from(row.target_port).map_err(AppError::internal)?,
        protocol: row.protocol,
    })
}

async fn insert_mounts(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    mounts: Vec<MountRecord>,
) -> AppResult<()> {
    for mount in mounts {
        sqlx::query!(
            "INSERT INTO application_mounts (application_id, target, kind, source, read_only)
             VALUES ($1, $2, $3, $4, $5)",
            id,
            mount.target,
            mount.kind,
            mount.source,
            mount.read_only
        )
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    }
    Ok(())
}

async fn insert_ports(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    ports: Vec<PortRecord>,
) -> AppResult<()> {
    for port in ports {
        let held_by_database = sqlx::query_scalar!(
            "SELECT EXISTS (
                 SELECT 1 FROM databases d JOIN applications a ON a.id = $2
                 WHERE d.external_port = $1
                   AND d.server_id IS NOT DISTINCT FROM a.server_id) AS \"held!\"",
            i32::from(port.published),
            id
        )
        .fetch_one(&mut **tx)
        .await
        .map_err(db_error)?;
        if held_by_database && port.protocol == "tcp" {
            return Err(AppError::conflict("ALREADY_EXISTS"));
        }
        sqlx::query!(
            "INSERT INTO application_ports (application_id, published_port, target_port, protocol, server_id)
             SELECT a.id, $2, $3, $4, a.server_id FROM applications a WHERE a.id = $1",
            id,
            i32::from(port.published),
            i32::from(port.target),
            port.protocol
        )
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    }
    Ok(())
}

#[async_trait]
impl RuntimeConfigRepo for PgStore {
    async fn runtime_config(&self, application_id: Id) -> AppResult<RuntimeConfigRecord> {
        let id = application_id.as_uuid();
        let mounts = sqlx::query_as!(
            MountRecord,
            "SELECT kind, source, target, read_only FROM application_mounts
             WHERE application_id = $1 ORDER BY target",
            id
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let ports = sqlx::query_as!(
            PortRow,
            "SELECT published_port, target_port, protocol FROM application_ports
             WHERE application_id = $1 ORDER BY published_port, protocol",
            id
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)?;
        let ports = ports.into_iter().map(port).collect::<AppResult<_>>()?;
        Ok(RuntimeConfigRecord { mounts, ports })
    }

    async fn replace_runtime_config(
        &self,
        application_id: Id,
        config: RuntimeConfigRecord,
    ) -> AppResult<()> {
        let id = application_id.as_uuid();
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        sqlx::query!("SELECT id FROM applications WHERE id = $1 FOR UPDATE", id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_error)?;
        sqlx::query!(
            "DELETE FROM application_mounts WHERE application_id = $1",
            id
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        sqlx::query!(
            "DELETE FROM application_ports WHERE application_id = $1",
            id
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        insert_mounts(&mut tx, id, config.mounts).await?;
        insert_ports(&mut tx, id, config.ports).await?;
        tx.commit().await.map_err(db_error)
    }

    async fn files(&self, application_id: Id) -> AppResult<Vec<FileRecord>> {
        application_files::list(&self.pool, application_id).await
    }

    async fn save_file(&self, application_id: Id, file: NewFile) -> AppResult<()> {
        application_files::save(&self.pool, application_id, file).await
    }

    async fn delete_file(&self, application_id: Id, path: &str) -> AppResult<bool> {
        application_files::delete(&self.pool, application_id, path).await
    }

    async fn workload(&self, application_id: Id) -> AppResult<WorkloadRecord> {
        workload::load(&self.pool, application_id.as_uuid()).await
    }

    async fn replace_workload(&self, application_id: Id, record: WorkloadRecord) -> AppResult<()> {
        workload::save(&self.pool, application_id.as_uuid(), record).await
    }
}
