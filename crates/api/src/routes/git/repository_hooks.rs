use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::actor;
use crate::dto::{RepositoryHookDto, RepositoryHookStateDto};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/applications/{id}/repository-hook",
    tag = "git",
    description = "Asks the Git host whether it reports pushes of the connected repository to this panel",
    params(("id" = Uuid, Path, description = "Application id")),
    responses((status = 200, body = RepositoryHookStateDto), (status = 404, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn get_repository_hook(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<RepositoryHookStateDto>> {
    let hook = state
        .applications
        .repository_hook(&principal, id.into())
        .await?;
    Ok(Json(hook.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/applications/{id}/repository-hook",
    tag = "git",
    description = "Adds the webhook to the connected repository if it is missing",
    params(("id" = Uuid, Path, description = "Application id")),
    responses((status = 200, body = RepositoryHookStateDto), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn add_repository_hook(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<RepositoryHookStateDto>> {
    let hook = state
        .applications
        .add_repository_hook(actor(&principal, &client), id.into())
        .await?;
    Ok(Json(hook.into()))
}

#[derive(OpenApi)]
#[openapi(
    paths(get_repository_hook, add_repository_hook),
    components(schemas(RepositoryHookDto, RepositoryHookStateDto))
)]
pub(super) struct RepositoryHookApi;

pub(super) fn repository_hook_routes() -> Router<AppState> {
    Router::new().route(
        "/applications/{id}/repository-hook",
        get(get_repository_hook).post(add_repository_hook),
    )
}
