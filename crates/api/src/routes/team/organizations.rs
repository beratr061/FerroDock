use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::{actor, limited};
use crate::dto::{MeResponse, OrganizationRequest, PasswordConfirmation};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::rate_limit::CredentialLimiter;
use crate::state::AppState;

#[utoipa::path(
    post,
    path = "/api/v1/auth/confirm",
    tag = "auth",
    description = "Checks the password of the signed-in user again. Deletions, team changes and other sensitive requests answer 403 with the reason CONFIRMATION_REQUIRED unless this happened in the last five minutes; a fresh sign-in counts too",
    request_body = PasswordConfirmation,
    responses((status = 204), (status = 403, body = ErrorEnvelope))
)]
pub async fn confirm_password(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<PasswordConfirmation>,
) -> ApiResult<StatusCode> {
    let password = request.password.into_inner();
    let ip = client.ip_address.as_deref();
    state.auth.confirm_session(&principal, password, ip).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations",
    tag = "team",
    description = "Creates an organization owned by the caller and switches to it. It starts without a server: the panel's own server belongs to the first organization only. Requires the owner role there",
    request_body = OrganizationRequest,
    responses(
        (status = 201, body = MeResponse),
        (status = 403, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn create_organization(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<OrganizationRequest>,
) -> ApiResult<(StatusCode, Json<MeResponse>)> {
    let actor = actor(&principal, &client);
    let id = state
        .teams
        .create_organization(actor, &request.name)
        .await?;
    let user = state.auth.switch_organization(&principal, id).await?;
    Ok((StatusCode::CREATED, Json(user.into())))
}

#[utoipa::path(
    patch,
    path = "/api/v1/organizations",
    tag = "team",
    description = "Renames the active organization; requires the owner role",
    request_body = OrganizationRequest,
    responses((status = 204), (status = 403, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn rename_organization(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<OrganizationRequest>,
) -> ApiResult<StatusCode> {
    state
        .teams
        .rename_organization(actor(&principal, &client), &request.name)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    delete,
    path = "/api/v1/organizations",
    tag = "team",
    description = "Deletes the active organization once it has no projects, servers or backup destinations. The first organization cannot be deleted. Requires the owner role",
    responses((status = 204), (status = 403, body = ErrorEnvelope), (status = 409, body = ErrorEnvelope))
)]
pub async fn delete_organization(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
) -> ApiResult<StatusCode> {
    state
        .teams
        .delete_organization(actor(&principal, &client))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/organizations/{id}/switch",
    tag = "team",
    description = "Makes another organization of the caller the active one for this session",
    params(("id" = Uuid, Path, description = "Organization id")),
    responses((status = 200, body = MeResponse), (status = 404, body = ErrorEnvelope))
)]
pub async fn switch_organization(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<MeResponse>> {
    let user = state
        .auth
        .switch_organization(&principal, id.into())
        .await?;
    Ok(Json(user.into()))
}

#[derive(OpenApi)]
#[openapi(
    paths(
        confirm_password,
        create_organization,
        rename_organization,
        delete_organization,
        switch_organization
    ),
    components(schemas(OrganizationRequest))
)]
pub(super) struct OrganizationApi;

pub(super) fn organization_routes(limiter: Option<&CredentialLimiter>) -> Router<AppState> {
    Router::new()
        .route("/auth/confirm", limited(post(confirm_password), limiter))
        .route(
            "/organizations",
            post(create_organization)
                .patch(rename_organization)
                .delete(delete_organization),
        )
        .route("/organizations/{id}/switch", post(switch_organization))
}
