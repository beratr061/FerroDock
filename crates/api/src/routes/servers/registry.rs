use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, put};
use axum::{Json, Router};
use ferrodock_domain::auth::Role;
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::actor;
use crate::dto::{
    DeleteServerQuery, ServerDto, ServerNeedDto, ServerReportDto, ServerRequest, ServerStatusDto,
};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/servers",
    tag = "servers",
    description = "Lists the remote servers; the panel's own server is not part of the list. Requires the developer role, and only owners see the check report",
    responses((status = 200, body = Vec<ServerDto>), (status = 403, body = ErrorEnvelope))
)]
pub async fn list_servers(
    State(state): State<AppState>,
    Auth(principal): Auth,
) -> ApiResult<Json<Vec<ServerDto>>> {
    let owner = principal.require(Role::Owner).is_ok();
    let servers = state.servers.list(&principal).await?;
    let described = servers.into_iter().map(|mut server| {
        server.report = server.report.filter(|_| owner);
        ServerDto::from(server)
    });
    Ok(Json(described.collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/servers",
    tag = "servers",
    description = "Adds a server reached over SSH. Nothing is changed on it until it is set up; requires the owner role",
    request_body = ServerRequest,
    responses(
        (status = 201, body = ServerDto),
        (status = 403, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn create_server(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<ServerRequest>,
) -> ApiResult<(StatusCode, Json<ServerDto>)> {
    let server = state
        .servers
        .create(actor(&principal, &client), request.into())
        .await?;
    Ok((StatusCode::CREATED, Json(server.into())))
}

#[utoipa::path(
    put,
    path = "/api/v1/servers/{id}",
    tag = "servers",
    description = "Replaces a server's settings. A new host or port forgets the pinned host key, and a changed connection has to be checked again",
    params(("id" = Uuid, Path, description = "Server id")),
    request_body = ServerRequest,
    responses(
        (status = 200, body = ServerDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn update_server(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<ServerRequest>,
) -> ApiResult<Json<ServerDto>> {
    let server = state
        .servers
        .update(actor(&principal, &client), id.into(), request.into())
        .await?;
    Ok(Json(server.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/servers/{id}",
    tag = "servers",
    description = "Forgets a server. One with applications or databases is refused unless abandon is true, which removes their records and leaves whatever runs on the server untouched",
    params(("id" = Uuid, Path, description = "Server id"), DeleteServerQuery),
    responses(
        (status = 204),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn delete_server(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Query(query): Query<DeleteServerQuery>,
) -> ApiResult<StatusCode> {
    let abandon = query.abandon.unwrap_or(false);
    state
        .servers
        .delete(actor(&principal, &client), id.into(), abandon)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(OpenApi)]
#[openapi(
    paths(list_servers, create_server, update_server, delete_server),
    components(schemas(
        ServerDto,
        ServerNeedDto,
        ServerReportDto,
        ServerRequest,
        ServerStatusDto
    ))
)]
pub(super) struct ServerApi;

pub(super) fn registry_routes() -> Router<AppState> {
    Router::new()
        .route("/servers", get(list_servers).post(create_server))
        .route("/servers/{id}", put(update_server).delete(delete_server))
}
