use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use crate::dto::{ApplicationDto, CloneRequest, DatabaseDto, MoveRequest};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::routes::actor;
use crate::state::AppState;

#[utoipa::path(
    post,
    path = "/api/v1/applications/{id}/clone",
    tag = "applications",
    description = "Copies an application into an environment with its source, variables, files, limits and deploy settings. Domains, published ports, backups and stored data are not copied; scheduled tasks are copied switched off. Requires the developer role",
    params(("id" = Uuid, Path, description = "Application id")),
    request_body = CloneRequest,
    responses(
        (status = 201, body = ApplicationDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn clone_application(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<CloneRequest>,
) -> ApiResult<(StatusCode, Json<ApplicationDto>)> {
    let copy = state
        .organizing
        .clone_application(actor(&principal, &client), id.into(), request.into())
        .await?;
    Ok((StatusCode::CREATED, Json(copy.into())))
}

#[utoipa::path(
    post,
    path = "/api/v1/applications/{id}/move",
    tag = "applications",
    description = "Moves an application to another environment; the running container is left alone and shared variables of the new environment apply from the next deployment. Requires the developer role",
    params(("id" = Uuid, Path, description = "Application id")),
    request_body = MoveRequest,
    responses(
        (status = 200, body = ApplicationDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn move_application(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<MoveRequest>,
) -> ApiResult<Json<ApplicationDto>> {
    let environment_id = request.environment_id.into();
    let moved = state
        .organizing
        .move_application(actor(&principal, &client), id.into(), environment_id)
        .await?;
    Ok(Json(moved.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/databases/{id}/clone",
    tag = "databases",
    description = "Starts an empty database of the same engine, version and limits with new passwords; the data is not copied. Requires the developer role",
    params(("id" = Uuid, Path, description = "Database id")),
    request_body = CloneRequest,
    responses(
        (status = 201, body = DatabaseDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn clone_database(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<CloneRequest>,
) -> ApiResult<(StatusCode, Json<DatabaseDto>)> {
    let copy = state
        .database_organizer
        .clone_database(actor(&principal, &client), id.into(), request.into())
        .await?;
    Ok((StatusCode::CREATED, Json(copy.into())))
}

#[utoipa::path(
    post,
    path = "/api/v1/databases/{id}/move",
    tag = "databases",
    description = "Moves a database to another environment without restarting it; requires the developer role",
    params(("id" = Uuid, Path, description = "Database id")),
    request_body = MoveRequest,
    responses(
        (status = 200, body = DatabaseDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn move_database(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<MoveRequest>,
) -> ApiResult<Json<DatabaseDto>> {
    let environment_id = request.environment_id.into();
    let moved = state
        .database_organizer
        .move_database(actor(&principal, &client), id.into(), environment_id)
        .await?;
    Ok(Json(moved.into()))
}
