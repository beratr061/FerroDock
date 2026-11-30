use ferrodock_core::{AppResult, Id};
use sqlx::PgPool;

use super::db_error;
use crate::applications::GitCredentialRecord;

pub(super) async fn find(pool: &PgPool, id: Id) -> AppResult<Option<GitCredentialRecord>> {
    sqlx::query_as!(
        GitCredentialRecord,
        "SELECT username, token_enc FROM application_git_credentials WHERE application_id = $1",
        id.as_uuid()
    )
    .fetch_optional(pool)
    .await
    .map_err(db_error)
}

pub(super) async fn replace(
    pool: &PgPool,
    id: Id,
    credential: Option<GitCredentialRecord>,
) -> AppResult<()> {
    let Some(credential) = credential else {
        sqlx::query!(
            "DELETE FROM application_git_credentials WHERE application_id = $1",
            id.as_uuid()
        )
        .execute(pool)
        .await
        .map_err(db_error)?;
        return Ok(());
    };
    sqlx::query!(
        "INSERT INTO application_git_credentials (application_id, username, token_enc)
         VALUES ($1, $2, $3)
         ON CONFLICT (application_id) DO UPDATE
         SET username = $2, token_enc = $3, updated_at = now()",
        id.as_uuid(),
        credential.username,
        credential.token_enc
    )
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(db_error)
}
