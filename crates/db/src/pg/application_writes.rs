use ferrodock_core::{AppResult, Id};
use sqlx::PgConnection;

use super::application_rows::{SourceColumns, source_columns};
use super::db_error;
use crate::applications::{ApplicationFields, NewApplication};

pub(super) async fn insert_application(
    connection: &mut PgConnection,
    application: &NewApplication,
) -> AppResult<()> {
    let source = source_columns(&application.fields.source);
    insert_row(connection, application, &source).await?;
    write_options(connection, application.id, &application.fields, &source).await
}

async fn insert_row(
    connection: &mut PgConnection,
    application: &NewApplication,
    source: &SourceColumns<'_>,
) -> AppResult<()> {
    sqlx::query!(
        "INSERT INTO applications (id, environment_id, server_id, slug, name, source_kind,
         git_url, git_branch, build_kind, build_path, build_context, image, compose_content)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        application.id.as_uuid(),
        application.environment_id.as_uuid(),
        application.server_id.map(|id| id.as_uuid()),
        application.slug,
        application.fields.name,
        source.kind,
        source.git_url,
        source.git_branch,
        source.build_kind,
        source.build_path,
        source.build_context,
        source.image,
        source.compose_content
    )
    .execute(connection)
    .await
    .map(|_| ())
    .map_err(db_error)
}

pub(super) async fn update_application(
    connection: &mut PgConnection,
    id: Id,
    fields: &ApplicationFields,
) -> AppResult<()> {
    let source = source_columns(&fields.source);
    sqlx::query!(
        "UPDATE applications SET name = $2, source_kind = $3, git_url = $4, git_branch = $5,
         build_kind = $6, build_path = $7, build_context = $8, image = $9,
         compose_content = $10, updated_at = now()
         WHERE id = $1",
        id.as_uuid(),
        fields.name,
        source.kind,
        source.git_url,
        source.git_branch,
        source.build_kind,
        source.build_path,
        source.build_context,
        source.image,
        source.compose_content
    )
    .execute(&mut *connection)
    .await
    .map_err(db_error)?;
    write_options(connection, id, fields, &source).await
}

async fn write_options(
    connection: &mut PgConnection,
    id: Id,
    fields: &ApplicationFields,
    source: &SourceColumns<'_>,
) -> AppResult<()> {
    let key = fields.deploy_key.as_ref();
    sqlx::query!(
        "UPDATE applications SET description = $2, strategy = $3, deploy_key_public = $4,
         deploy_key_private_enc = $5, build_options = $6, git_connection_id = $7
         WHERE id = $1",
        id.as_uuid(),
        fields.description,
        fields.strategy,
        key.map(|key| key.public.as_str()),
        key.map(|key| key.private_enc.as_str()),
        &source.build_options as _,
        source.connection_id
    )
    .execute(connection)
    .await
    .map(|_| ())
    .map_err(db_error)
}
