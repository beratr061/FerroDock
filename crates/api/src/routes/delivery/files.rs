use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::super::actor;
use crate::dto::{ApplicationFileDto, FileContentDto, FilePathQuery, SaveFileRequest};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/applications/{id}/files",
    tag = "applications",
    description = "Lists the files written into the container before it starts; contents are read separately",
    params(("id" = Uuid, Path, description = "Application id")),
    responses((status = 200, body = Vec<ApplicationFileDto>), (status = 404, body = ErrorEnvelope))
)]
pub async fn list_files(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Vec<ApplicationFileDto>>> {
    let files = state.runtime_configs.files(&principal, id.into()).await?;
    Ok(Json(files.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    put,
    path = "/api/v1/applications/{id}/files",
    tag = "applications",
    description = "Creates or replaces one text file at an absolute container path. Contents are stored encrypted and applied on the next deployment",
    params(("id" = Uuid, Path, description = "Application id")),
    request_body = SaveFileRequest,
    responses(
        (status = 200, body = Vec<ApplicationFileDto>),
        (status = 403, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn save_file(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<SaveFileRequest>,
) -> ApiResult<Json<Vec<ApplicationFileDto>>> {
    let actor = actor(&principal, &client);
    let files = state
        .runtime_configs
        .save_file(actor, id.into(), &request.path, &request.content)
        .await?;
    Ok(Json(files.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/applications/{id}/files",
    tag = "applications",
    description = "Removes a file from the next deployment",
    params(("id" = Uuid, Path, description = "Application id"), FilePathQuery),
    responses((status = 204), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope))
)]
pub async fn delete_file(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Query(query): Query<FilePathQuery>,
) -> ApiResult<StatusCode> {
    state
        .runtime_configs
        .delete_file(actor(&principal, &client), id.into(), &query.path)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/applications/{id}/files/read",
    tag = "applications",
    description = "Returns the contents of one file; every read is written to the audit log",
    params(("id" = Uuid, Path, description = "Application id"), FilePathQuery),
    responses(
        (status = 200, body = FileContentDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope)
    )
)]
pub async fn read_file(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Query(query): Query<FilePathQuery>,
) -> ApiResult<Json<FileContentDto>> {
    let content = state
        .runtime_configs
        .read_file(actor(&principal, &client), id.into(), &query.path)
        .await?;
    Ok(Json(FileContentDto { content }))
}
