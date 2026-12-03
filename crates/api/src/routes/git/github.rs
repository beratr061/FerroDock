use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use utoipa::OpenApi;

use super::super::actor;
use crate::dto::{
    FinishGithubAppRequest, GitConnectionDto, GithubAppStartDto, StartGithubAppRequest,
};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    post,
    path = "/api/v1/git-connections/github",
    tag = "git",
    description = "Prepares a private GitHub App. Post the manifest as a form field to the returned address; GitHub sends the browser back with a code and the state",
    request_body = StartGithubAppRequest,
    responses((status = 200, body = GithubAppStartDto), (status = 403, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn start_github_app(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<StartGithubAppRequest>,
) -> ApiResult<Json<GithubAppStartDto>> {
    let start = state
        .git_connections
        .begin_github(actor(&principal, &client), request.organization.as_deref())
        .await?;
    Ok(Json(start.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/git-connections/github/finish",
    tag = "git",
    description = "Exchanges the code GitHub returned for the credentials of the new app. The state works once and only for the user who started",
    request_body = FinishGithubAppRequest,
    responses((status = 201, body = GitConnectionDto), (status = 403, body = ErrorEnvelope), (status = 409, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn finish_github_app(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<FinishGithubAppRequest>,
) -> ApiResult<(StatusCode, Json<GitConnectionDto>)> {
    let connection = state
        .git_connections
        .complete_github(actor(&principal, &client), &request.code, &request.state)
        .await?;
    Ok((StatusCode::CREATED, Json(connection.into())))
}

#[derive(OpenApi)]
#[openapi(
    paths(start_github_app, finish_github_app),
    components(schemas(FinishGithubAppRequest, GithubAppStartDto, StartGithubAppRequest))
)]
pub(super) struct GithubApi;

pub(super) fn github_routes() -> Router<AppState> {
    Router::new()
        .route("/git-connections/github", post(start_github_app))
        .route("/git-connections/github/finish", post(finish_github_app))
}
