use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use ferrodock_infra::docker::ContainerStats;
use utoipa::OpenApi;
use uuid::Uuid;

use crate::dto::{ContainerStatsDto, ServerQuery};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::Auth;
use crate::state::AppState;

fn listed(stats: Vec<ContainerStats>) -> Json<Vec<ContainerStatsDto>> {
    Json(stats.into_iter().map(Into::into).collect())
}

#[utoipa::path(
    get,
    path = "/api/v1/docker/stats",
    tag = "monitoring",
    description = "Current use of every running container on the panel's server or on server_id. 100 percent is one processor core; traffic counts from the start of the container. Takes about a second; requires the admin role",
    params(ServerQuery),
    responses((status = 200, body = Vec<ContainerStatsDto>), (status = 403, body = ErrorEnvelope))
)]
pub async fn server_container_stats(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Query(query): Query<ServerQuery>,
) -> ApiResult<Json<Vec<ContainerStatsDto>>> {
    let server_id = query.server_id.map(Into::into);
    let found = state
        .monitoring
        .container_stats(&principal, server_id)
        .await?;
    Ok(listed(found))
}

#[utoipa::path(
    get,
    path = "/api/v1/applications/{id}/stats",
    tag = "monitoring",
    description = "Current use of the running containers of an application, as in the server-wide list",
    params(("id" = Uuid, Path, description = "Application id")),
    responses((status = 200, body = Vec<ContainerStatsDto>), (status = 404, body = ErrorEnvelope))
)]
pub async fn application_stats(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Vec<ContainerStatsDto>>> {
    Ok(listed(
        state.applications.stats(&principal, id.into()).await?,
    ))
}

#[utoipa::path(
    get,
    path = "/api/v1/databases/{id}/stats",
    tag = "monitoring",
    description = "Current use of the container of a database, as in the server-wide list",
    params(("id" = Uuid, Path, description = "Database id")),
    responses((status = 200, body = Vec<ContainerStatsDto>), (status = 404, body = ErrorEnvelope))
)]
pub async fn database_stats(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Vec<ContainerStatsDto>>> {
    Ok(listed(state.databases.stats(&principal, id.into()).await?))
}

#[derive(OpenApi)]
#[openapi(
    paths(server_container_stats, application_stats, database_stats),
    components(schemas(ContainerStatsDto))
)]
pub(super) struct ContainerStatsApi;

pub(super) fn container_stats_routes() -> Router<AppState> {
    Router::new()
        .route("/docker/stats", get(server_container_stats))
        .route("/applications/{id}/stats", get(application_stats))
        .route("/databases/{id}/stats", get(database_stats))
}
