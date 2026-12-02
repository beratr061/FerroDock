use ferrodock_core::{AppResult, Id};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::db_error;
use crate::variables::{NewVariable, SharedOwner, VariableRecord};

type OwnerColumns = (Option<Uuid>, Option<Uuid>, Option<Uuid>);

fn columns(owner: SharedOwner) -> OwnerColumns {
    match owner {
        SharedOwner::Organization(id) => (Some(id.as_uuid()), None, None),
        SharedOwner::Project(id) => (None, Some(id.as_uuid()), None),
        SharedOwner::Environment(id) => (None, None, Some(id.as_uuid())),
    }
}

pub(super) async fn list(pool: &PgPool, owner: SharedOwner) -> AppResult<Vec<VariableRecord>> {
    let (organization, project, environment) = columns(owner);
    sqlx::query_as!(
        VariableRecord,
        "SELECT key, value_enc, secret, 'runtime' AS \"scope!\", updated_at
         FROM shared_variables
         WHERE organization_id IS NOT DISTINCT FROM $1 AND project_id IS NOT DISTINCT FROM $2
           AND environment_id IS NOT DISTINCT FROM $3
         ORDER BY key",
        organization,
        project,
        environment
    )
    .fetch_all(pool)
    .await
    .map_err(db_error)
}

async fn insert(
    tx: &mut Transaction<'_, Postgres>,
    owner: OwnerColumns,
    variable: NewVariable,
) -> AppResult<()> {
    sqlx::query!(
        "INSERT INTO shared_variables
         (id, organization_id, project_id, environment_id, key, value_enc, secret)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
        Id::new().as_uuid(),
        owner.0,
        owner.1,
        owner.2,
        variable.key,
        variable.value_enc,
        variable.secret
    )
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(db_error)
}

async fn lock_and_clear(tx: &mut Transaction<'_, Postgres>, owner: OwnerColumns) -> AppResult<()> {
    let lock = format!("shared-variables:{owner:?}");
    sqlx::query!("SELECT pg_advisory_xact_lock(hashtext($1))", lock)
        .execute(&mut **tx)
        .await
        .map_err(db_error)?;
    sqlx::query!(
        "DELETE FROM shared_variables
         WHERE organization_id IS NOT DISTINCT FROM $1 AND project_id IS NOT DISTINCT FROM $2
           AND environment_id IS NOT DISTINCT FROM $3",
        owner.0,
        owner.1,
        owner.2
    )
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(db_error)
}

pub(super) async fn replace(
    pool: &PgPool,
    owner: SharedOwner,
    variables: Vec<NewVariable>,
) -> AppResult<()> {
    let owner = columns(owner);
    let mut tx = pool.begin().await.map_err(db_error)?;
    lock_and_clear(&mut tx, owner).await?;
    for variable in variables {
        insert(&mut tx, owner, variable).await?;
    }
    tx.commit().await.map_err(db_error)
}
