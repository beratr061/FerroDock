use async_trait::async_trait;
use ferrodock_core::AppResult;

use super::{PgStore, db_error, shared_variables};
use crate::variables::{NewVariable, SharedOwner, VariableRecord, VariableRepo, VariableSet};

#[async_trait]
impl VariableRepo for PgStore {
    async fn list(&self, set: VariableSet) -> AppResult<Vec<VariableRecord>> {
        sqlx::query_as!(
            VariableRecord,
            "SELECT key, value_enc, secret, scope, updated_at FROM application_variables
             WHERE application_id = $1 AND preview = $2 ORDER BY key",
            set.application_id.as_uuid(),
            set.preview
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_error)
    }

    async fn replace(&self, set: VariableSet, variables: Vec<NewVariable>) -> AppResult<()> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        sqlx::query!(
            "SELECT id FROM applications WHERE id = $1 FOR UPDATE",
            set.application_id.as_uuid()
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_error)?;
        sqlx::query!(
            "DELETE FROM application_variables WHERE application_id = $1 AND preview = $2",
            set.application_id.as_uuid(),
            set.preview
        )
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        for variable in variables {
            sqlx::query!(
                "INSERT INTO application_variables (application_id, preview, key, value_enc, secret, scope)
                 VALUES ($1, $2, $3, $4, $5, $6)",
                set.application_id.as_uuid(),
                set.preview,
                variable.key,
                variable.value_enc,
                variable.secret,
                variable.scope
            )
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        }
        tx.commit().await.map_err(db_error)
    }

    async fn add_missing(&self, set: VariableSet, variables: Vec<NewVariable>) -> AppResult<()> {
        for variable in variables {
            sqlx::query!(
                "INSERT INTO application_variables (application_id, preview, key, value_enc, secret, scope)
                 VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT DO NOTHING",
                set.application_id.as_uuid(),
                set.preview,
                variable.key,
                variable.value_enc,
                variable.secret,
                variable.scope
            )
            .execute(&self.pool)
            .await
            .map_err(db_error)?;
        }
        Ok(())
    }

    async fn shared(&self, owner: SharedOwner) -> AppResult<Vec<VariableRecord>> {
        shared_variables::list(&self.pool, owner).await
    }

    async fn replace_shared(
        &self,
        owner: SharedOwner,
        variables: Vec<NewVariable>,
    ) -> AppResult<()> {
        shared_variables::replace(&self.pool, owner, variables).await
    }
}
