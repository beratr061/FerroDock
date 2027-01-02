use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, put};
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;

use super::limited;
use crate::dto::{
    ChangeEmailRequest, ChangePasswordRequest, MeResponse, OpenSessionDto, RenameAccountRequest,
};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::rate_limit::CredentialLimiter;
use crate::state::AppState;

#[utoipa::path(
    put,
    path = "/api/v1/auth/name",
    tag = "auth",
    description = "Changes the display name of the signed-in user",
    request_body = RenameAccountRequest,
    responses((status = 200, body = MeResponse), (status = 422, body = ErrorEnvelope))
)]
pub async fn rename_account(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<RenameAccountRequest>,
) -> ApiResult<Json<MeResponse>> {
    let ip = client.ip_address.as_deref();
    let user = state
        .auth
        .rename_account(&principal, &request.name, ip)
        .await?;
    Ok(Json(user.into()))
}

#[utoipa::path(
    put,
    path = "/api/v1/auth/email",
    tag = "auth",
    description = "Changes the sign-in email after re-checking the password",
    request_body = ChangeEmailRequest,
    responses(
        (status = 200, body = MeResponse),
        (status = 403, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn change_email(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<ChangeEmailRequest>,
) -> ApiResult<Json<MeResponse>> {
    let ip = client.ip_address.as_deref();
    let change = (request.email.as_str(), request.password.into_inner());
    let user = state.auth.change_email(&principal, change, ip).await?;
    Ok(Json(user.into()))
}

#[utoipa::path(
    put,
    path = "/api/v1/auth/password",
    tag = "auth",
    description = "Changes the password after checking the current one and signs out every other session. API keys keep working",
    request_body = ChangePasswordRequest,
    responses(
        (status = 204),
        (status = 403, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn change_password(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<ChangePasswordRequest>,
) -> ApiResult<StatusCode> {
    let ip = client.ip_address.as_deref();
    state
        .auth
        .change_password(&principal, request.into(), ip)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/sessions",
    tag = "auth",
    description = "Lists the open sessions of the signed-in user, most recently used first. The last use is recorded at most once an hour",
    responses((status = 200, body = Vec<OpenSessionDto>), (status = 403, body = ErrorEnvelope))
)]
pub async fn list_sessions(
    State(state): State<AppState>,
    Auth(principal): Auth,
) -> ApiResult<Json<Vec<OpenSessionDto>>> {
    let sessions = state.auth.open_sessions(&principal).await?;
    Ok(Json(sessions.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/auth/sessions",
    tag = "auth",
    description = "Signs out every session of the signed-in user except the current one",
    responses((status = 204), (status = 403, body = ErrorEnvelope))
)]
pub async fn end_other_sessions(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
) -> ApiResult<StatusCode> {
    let ip = client.ip_address.as_deref();
    state.auth.end_other_sessions(&principal, ip).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete,
    path = "/api/v1/auth/sessions/{id}",
    tag = "auth",
    description = "Signs out one session of the signed-in user",
    params(("id" = Uuid, Path, description = "Session id")),
    responses((status = 204), (status = 404, body = ErrorEnvelope))
)]
pub async fn end_session(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let ip = client.ip_address.as_deref();
    state.auth.end_session(&principal, id.into(), ip).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) fn account_routes(limiter: Option<&CredentialLimiter>) -> Router<AppState> {
    Router::new()
        .route("/auth/name", put(rename_account))
        .route("/auth/email", limited(put(change_email), limiter))
        .route("/auth/password", limited(put(change_password), limiter))
        .route(
            "/auth/sessions",
            get(list_sessions).delete(end_other_sessions),
        )
        .route("/auth/sessions/{id}", delete(end_session))
}

#[derive(OpenApi)]
#[openapi(
    paths(
        rename_account,
        change_email,
        change_password,
        list_sessions,
        end_other_sessions,
        end_session
    ),
    components(schemas(
        RenameAccountRequest,
        ChangeEmailRequest,
        ChangePasswordRequest,
        OpenSessionDto
    ))
)]
pub(crate) struct AccountApi;
