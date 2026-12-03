use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use ferrodock_core::AppResult;
use ferrodock_domain::audit::AuditRecord;
use ferrodock_domain::auth::{Principal, Role};
use ferrodock_infra::docker::{ContainerAction, DockerEngine};
use serde_json::json;
use uuid::Uuid;

use crate::dto::{
    ContainerActionRequest, ContainerDto, ContainerListQuery, EngineInfoDto, ServerQuery,
};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

async fn docker_on(
    state: &AppState,
    principal: &Principal,
    server_id: Option<Uuid>,
) -> AppResult<DockerEngine> {
    let server_id = server_id.map(Into::into);
    let host = state.fleet.owned_host(principal.organization_id, server_id);
    Ok(host.await?.docker)
}

#[utoipa::path(
    get,
    path = "/api/v1/docker/info",
    tag = "docker",
    description = "Docker engine version on the panel's server or on server_id; requires the admin role",
    params(ServerQuery),
    responses((status = 200, body = EngineInfoDto), (status = 503, body = ErrorEnvelope))
)]
pub async fn docker_info(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Query(query): Query<ServerQuery>,
) -> ApiResult<Json<EngineInfoDto>> {
    principal.require(Role::Admin)?;
    let docker = docker_on(&state, &principal, query.server_id).await?;
    Ok(Json(docker.info().await?.into()))
}

#[utoipa::path(
    get,
    path = "/api/v1/docker/containers",
    tag = "docker",
    description = "Containers on the panel's server or on server_id, running only unless all=true; requires the admin role",
    params(ContainerListQuery),
    responses((status = 200, body = Vec<ContainerDto>), (status = 403, body = ErrorEnvelope))
)]
pub async fn list_containers(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Query(query): Query<ContainerListQuery>,
) -> ApiResult<Json<Vec<ContainerDto>>> {
    principal.require(Role::Admin)?;
    let docker = docker_on(&state, &principal, query.server_id).await?;
    let containers = docker.list_containers(query.all.unwrap_or(false)).await?;
    Ok(Json(
        containers.into_iter().map(ContainerDto::from).collect(),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/docker/containers/{reference}/actions",
    tag = "docker",
    description = "Starts, stops or restarts a container by id or name; requires the admin role",
    params(("reference" = String, Path, description = "Container id or name")),
    request_body = ContainerActionRequest,
    responses(
        (status = 204),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn container_action(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(reference): Path<String>,
    Json(request): Json<ContainerActionRequest>,
) -> ApiResult<StatusCode> {
    principal.require(Role::Admin)?;
    let action = ContainerAction::from(request.action);
    let docker = docker_on(&state, &principal, request.server_id).await?;
    docker.apply(&reference, action).await?;
    let record = AuditRecord {
        action: "container.action",
        resource_type: "container",
        resource_id: None,
        metadata: json!({ "container": reference, "action": action, "server_id": request.server_id }),
        ip_address: client.ip_address.as_deref(),
    };
    state.audit.record(&principal, record).await;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) fn docker_routes() -> Router<AppState> {
    Router::new()
        .route("/docker/info", get(docker_info))
        .route("/docker/containers", get(list_containers))
        .route(
            "/docker/containers/{reference}/actions",
            post(container_action),
        )
}
