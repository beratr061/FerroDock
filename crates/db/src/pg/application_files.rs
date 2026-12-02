use ferrodock_core::{AppResult, Id};
use sqlx::PgPool;

use super::db_error;
use crate::runtime_config::{FileRecord, NewFile};

pub(super) async fn list(pool: &PgPool, id: Id) -> AppResult<Vec<FileRecord>> {
    sqlx::query_as!(
        FileRecord,
        "SELECT path, content_enc, size_bytes, updated_at FROM application_files
         WHERE application_id = $1 ORDER BY path",
        id.as_uuid()
    )
    .fetch_all(pool)
    .await
    .map_err(db_error)
}

pub(super) async fn save(pool: &PgPool, id: Id, file: NewFile) -> AppResult<()> {
    sqlx::query!(
        "INSERT INTO application_files (application_id, path, content_enc, size_bytes)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT (application_id, path) DO UPDATE
         SET content_enc = $3, size_bytes = $4, updated_at = now()",
        id.as_uuid(),
        file.path,
        file.content_enc,
        file.size_bytes
    )
    .execute(pool)
    .await
    .map(|_| ())
    .map_err(db_error)
}

pub(super) async fn delete(pool: &PgPool, id: Id, path: &str) -> AppResult<bool> {
    sqlx::query!(
        "DELETE FROM application_files WHERE application_id = $1 AND path = $2",
        id.as_uuid(),
        path
    )
    .execute(pool)
    .await
    .map(|result| result.rows_affected() > 0)
    .map_err(db_error)
}
