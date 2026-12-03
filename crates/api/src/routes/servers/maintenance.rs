use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::actor;
use super::server_ref;
use crate::dto::{
    ExposureDto, OpenPortDto, SafetyDto, ServerAuditDto, ServerDto, ServerSetupRequest,
};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    post,
    path = "/api/v1/servers/{id}/check",
    tag = "servers",
    description = "Connects and reports what the server has and what is missing, without changing it. The first successful connection pins the host key",
    params(("id" = Uuid, Path, description = "Server id")),
    responses(
        (status = 200, body = ServerDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn check_server(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<ServerDto>> {
    let server = state
        .servers
        .check(actor(&principal, &client), id.into())
        .await?;
    Ok(Json(server.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/servers/{id}/setup",
    tag = "servers",
    description = "Installs Docker if it is missing and prepares the network, folders and proxy. It runs in the background: the status stays preparing until it ends",
    params(("id" = Uuid, Path, description = "Server id")),
    request_body = ServerSetupRequest,
    responses(
        (status = 202, body = ServerDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn set_up_server(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<ServerSetupRequest>,
) -> ApiResult<(StatusCode, Json<ServerDto>)> {
    let email = request.acme_email.as_deref();
    let server = state
        .servers
        .set_up(actor(&principal, &client), id.into(), email)
        .await?;
    Ok((StatusCode::ACCEPTED, Json(server.into())))
}

#[utoipa::path(
    post,
    path = "/api/v1/servers/{id}/trust-host-key",
    tag = "servers",
    description = "Forgets the pinned host key and pins the one the server presents now. Use it only after a reinstall you know about",
    params(("id" = Uuid, Path, description = "Server id")),
    responses(
        (status = 200, body = ServerDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn trust_server_host_key(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<ServerDto>> {
    let server = state
        .servers
        .trust_new_host_key(actor(&principal, &client), id.into())
        .await?;
    Ok(Json(server.into()))
}

#[utoipa::path(
    get,
    path = "/api/v1/servers/{server}/audit",
    tag = "servers",
    description = "Reads the firewall, SSH, update and open port state of a server without changing anything; requires the owner role",
    params(("server" = String, Path, description = "Server id, or panel for the panel's own server")),
    responses(
        (status = 200, body = ServerAuditDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 503, body = ErrorEnvelope)
    )
)]
pub async fn audit_server(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(server): Path<String>,
) -> ApiResult<Json<ServerAuditDto>> {
    let report = state
        .servers
        .hardening(actor(&principal, &client), server_ref(&server)?)
        .await?;
    Ok(Json(report.into()))
}

#[derive(OpenApi)]
#[openapi(
    paths(check_server, set_up_server, trust_server_host_key, audit_server),
    components(schemas(
        ExposureDto,
        OpenPortDto,
        SafetyDto,
        ServerAuditDto,
        ServerSetupRequest
    ))
)]
pub(super) struct ServerMaintenanceApi;

pub(super) fn maintenance_routes() -> Router<AppState> {
    Router::new()
        .route("/servers/{id}/check", post(check_server))
        .route("/servers/{id}/setup", post(set_up_server))
        .route("/servers/{id}/trust-host-key", post(trust_server_host_key))
        .route("/servers/{id}/audit", get(audit_server))
}
