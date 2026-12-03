use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, put};
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;
use zeroize::Zeroizing;

use super::super::actor;
use crate::dto::{
    ConnectGitHostRequest, GitConnectionDto, GitRepositoryDto, GitRepositoryQuery, GitTokenRequest,
};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/git-connections",
    tag = "git",
    description = "Lists the Git hosts the organization is connected to; credentials are never returned",
    responses((status = 200, body = Vec<GitConnectionDto>), (status = 403, body = ErrorEnvelope))
)]
pub async fn list_git_connections(
    State(state): State<AppState>,
    Auth(principal): Auth,
) -> ApiResult<Json<Vec<GitConnectionDto>>> {
    let found = state.git_connections.list(&principal).await?;
    Ok(Json(found.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/git-connections",
    tag = "git",
    description = "Connects a GitLab, Gitea or Forgejo server with an access token. The token is checked against the server and stored encrypted",
    request_body = ConnectGitHostRequest,
    responses((status = 201, body = GitConnectionDto), (status = 403, body = ErrorEnvelope), (status = 409, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn connect_git_host(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<ConnectGitHostRequest>,
) -> ApiResult<(StatusCode, Json<GitConnectionDto>)> {
    let connection = state
        .git_connections
        .connect(actor(&principal, &client), request.into())
        .await?;
    Ok((StatusCode::CREATED, Json(connection.into())))
}

#[utoipa::path(
    put,
    path = "/api/v1/git-connections/{id}/token",
    tag = "git",
    description = "Replaces the access token of a GitLab, Gitea or Forgejo connection",
    params(("id" = Uuid, Path, description = "Connection id")),
    request_body = GitTokenRequest,
    responses((status = 204), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn replace_git_token(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<GitTokenRequest>,
) -> ApiResult<StatusCode> {
    let token = Zeroizing::new(request.token);
    state
        .git_connections
        .replace_token(actor(&principal, &client), id.into(), &token)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete,
    path = "/api/v1/git-connections/{id}",
    tag = "git",
    description = "Forgets a connection. Refused while applications still use it",
    params(("id" = Uuid, Path, description = "Connection id")),
    responses((status = 204), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope), (status = 409, body = ErrorEnvelope))
)]
pub async fn delete_git_connection(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    state
        .git_connections
        .remove(actor(&principal, &client), id.into())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/git-connections/{id}/repositories",
    tag = "git",
    description = "Lists the repositories the connection can read",
    params(("id" = Uuid, Path, description = "Connection id")),
    responses((status = 200, body = Vec<GitRepositoryDto>), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn list_git_repositories(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Vec<GitRepositoryDto>>> {
    let found = state
        .git_connections
        .repositories(&principal, id.into())
        .await?;
    Ok(Json(found.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    get,
    path = "/api/v1/git-connections/{id}/branches",
    tag = "git",
    description = "Lists the branches of one repository",
    params(("id" = Uuid, Path, description = "Connection id"), GitRepositoryQuery),
    responses((status = 200, body = Vec<String>), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn list_git_branches(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
    Query(query): Query<GitRepositoryQuery>,
) -> ApiResult<Json<Vec<String>>> {
    let branches = state
        .git_connections
        .branches(&principal, id.into(), &query.repository)
        .await?;
    Ok(Json(branches))
}

#[derive(OpenApi)]
#[openapi(
    paths(
        list_git_connections,
        connect_git_host,
        replace_git_token,
        delete_git_connection,
        list_git_repositories,
        list_git_branches
    ),
    components(schemas(
        ConnectGitHostRequest,
        GitConnectionDto,
        GitRepositoryDto,
        GitTokenRequest
    ))
)]
pub(super) struct ConnectionApi;

pub(super) fn connection_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/git-connections",
            get(list_git_connections).post(connect_git_host),
        )
        .route("/git-connections/{id}", delete(delete_git_connection))
        .route("/git-connections/{id}/token", put(replace_git_token))
        .route(
            "/git-connections/{id}/repositories",
            get(list_git_repositories),
        )
        .route("/git-connections/{id}/branches", get(list_git_branches))
}
