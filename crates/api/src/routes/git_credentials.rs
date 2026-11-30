use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;

use super::actor;
use crate::dto::{GitCredentialDto, GitCredentialRequest};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/applications/{id}/git-credentials",
    tag = "applications",
    description = "Tells whether an HTTPS access token is stored for cloning the repository; the token itself is never returned",
    params(("id" = Uuid, Path, description = "Application id")),
    responses((status = 200, body = GitCredentialDto), (status = 404, body = ErrorEnvelope))
)]
pub async fn get_git_credential(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<GitCredentialDto>> {
    let status = state
        .applications
        .git_credential(&principal, id.into())
        .await?;
    Ok(Json(status.into()))
}

#[utoipa::path(
    put,
    path = "/api/v1/applications/{id}/git-credentials",
    tag = "applications",
    description = "Stores an encrypted username and access token for an HTTPS repository. Git receives them through a credential helper, never in the URL or command line",
    params(("id" = Uuid, Path, description = "Application id")),
    request_body = GitCredentialRequest,
    responses(
        (status = 200, body = GitCredentialDto),
        (status = 403, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn set_git_credential(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<GitCredentialRequest>,
) -> ApiResult<Json<GitCredentialDto>> {
    let status = state
        .applications
        .set_git_credential(actor(&principal, &client), id.into(), request.into())
        .await?;
    Ok(Json(status.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/applications/{id}/git-credentials",
    tag = "applications",
    description = "Removes the stored HTTPS access token",
    params(("id" = Uuid, Path, description = "Application id")),
    responses((status = 204), (status = 403, body = ErrorEnvelope))
)]
pub async fn clear_git_credential(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    state
        .applications
        .clear_git_credential(actor(&principal, &client), id.into())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(OpenApi)]
#[openapi(
    paths(get_git_credential, set_git_credential, clear_git_credential),
    components(schemas(GitCredentialDto, GitCredentialRequest))
)]
pub(crate) struct GitCredentialApi;

pub(crate) fn git_credential_routes() -> Router<AppState> {
    Router::new().route(
        "/applications/{id}/git-credentials",
        get(get_git_credential)
            .put(set_git_credential)
            .delete(clear_git_credential),
    )
}
