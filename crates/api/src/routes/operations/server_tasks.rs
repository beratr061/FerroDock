use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use ferrodock_core::AppResult;
use ferrodock_domain::auth::Principal;
use ferrodock_domain::scheduled_tasks::TaskTarget;
use utoipa::OpenApi;

use super::super::{actor, server_ref};
use crate::dto::{ScheduledTaskDto, ScheduledTaskRequest};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

fn target(principal: &Principal, server: &str) -> AppResult<TaskTarget> {
    Ok(TaskTarget::Host {
        organization_id: principal.organization_id,
        server_id: server_ref(server)?,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/servers/{server}/tasks",
    tag = "tasks",
    description = "Lists the commands scheduled on a server with their latest run; requires the owner role",
    params(("server" = String, Path, description = "Server id, or panel for the panel's own server")),
    responses((status = 200, body = Vec<ScheduledTaskDto>), (status = 403, body = ErrorEnvelope))
)]
pub async fn list_server_tasks(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(server): Path<String>,
) -> ApiResult<Json<Vec<ScheduledTaskDto>>> {
    let target = target(&principal, &server)?;
    let tasks = state.scheduled_tasks.list(&principal, target).await?;
    let described = tasks
        .into_iter()
        .map(|(task, run)| ScheduledTaskDto::new(task, run));
    Ok(Json(described.collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/servers/{server}/tasks",
    tag = "tasks",
    description = "Schedules a command on the server itself, as the SSH user or as root on the panel's own server. The server's terminal has to be allowed; requires the owner role",
    params(("server" = String, Path, description = "Server id, or panel for the panel's own server")),
    request_body = ScheduledTaskRequest,
    responses(
        (status = 201, body = ScheduledTaskDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn create_server_task(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(server): Path<String>,
    Json(request): Json<ScheduledTaskRequest>,
) -> ApiResult<(StatusCode, Json<ScheduledTaskDto>)> {
    let target = target(&principal, &server)?;
    let task = state
        .scheduled_tasks
        .create(actor(&principal, &client), target, request.into())
        .await?;
    Ok((StatusCode::CREATED, Json(ScheduledTaskDto::new(task, None))))
}

#[derive(OpenApi)]
#[openapi(paths(list_server_tasks, create_server_task))]
pub(super) struct ServerTaskApi;

pub(super) fn server_task_routes() -> Router<AppState> {
    Router::new().route(
        "/servers/{id}/tasks",
        get(list_server_tasks).post(create_server_task),
    )
}
