use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use ferrodock_domain::scheduled_tasks::TaskTarget;
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::actor;
use crate::dto::{
    DeploymentLogDto, DeploymentLogQuery, ScheduledTaskDto, ScheduledTaskRequest, TaskRunDto,
};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/applications/{id}/tasks",
    tag = "tasks",
    description = "Lists the application's scheduled commands with their latest run",
    params(("id" = Uuid, Path, description = "Application id")),
    responses((status = 200, body = Vec<ScheduledTaskDto>), (status = 404, body = ErrorEnvelope))
)]
pub async fn list_tasks(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Vec<ScheduledTaskDto>>> {
    let target = TaskTarget::Application(id.into());
    let tasks = state.scheduled_tasks.list(&principal, target).await?;
    let described = tasks
        .into_iter()
        .map(|(task, run)| ScheduledTaskDto::new(task, run));
    Ok(Json(described.collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/applications/{id}/tasks",
    tag = "tasks",
    description = "Schedules a command inside the application's running container. schedule is a five-field cron expression read in timezone; Compose applications also name the service",
    params(("id" = Uuid, Path, description = "Application id")),
    request_body = ScheduledTaskRequest,
    responses(
        (status = 201, body = ScheduledTaskDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn create_task(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<ScheduledTaskRequest>,
) -> ApiResult<(StatusCode, Json<ScheduledTaskDto>)> {
    let target = TaskTarget::Application(id.into());
    let task = state
        .scheduled_tasks
        .create(actor(&principal, &client), target, request.into())
        .await?;
    Ok((StatusCode::CREATED, Json(ScheduledTaskDto::new(task, None))))
}

#[utoipa::path(
    put,
    path = "/api/v1/tasks/{id}",
    tag = "tasks",
    params(("id" = Uuid, Path, description = "Task id")),
    request_body = ScheduledTaskRequest,
    responses(
        (status = 200, body = ScheduledTaskDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn update_task(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<ScheduledTaskRequest>,
) -> ApiResult<Json<ScheduledTaskDto>> {
    let task = state
        .scheduled_tasks
        .update(actor(&principal, &client), id.into(), request.into())
        .await?;
    Ok(Json(ScheduledTaskDto::new(task, None)))
}

#[utoipa::path(
    delete,
    path = "/api/v1/tasks/{id}",
    tag = "tasks",
    description = "Removes the task with its history and stops a run in progress",
    params(("id" = Uuid, Path, description = "Task id")),
    responses((status = 204), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope))
)]
pub async fn delete_task(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    state
        .scheduled_tasks
        .delete(actor(&principal, &client), id.into())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/tasks/{id}/runs",
    tag = "tasks",
    description = "Lists the latest 50 runs, newest first. A run that was due while the previous one was still active is listed as cancelled with TASK_STILL_RUNNING",
    params(("id" = Uuid, Path, description = "Task id")),
    responses((status = 200, body = Vec<TaskRunDto>), (status = 404, body = ErrorEnvelope))
)]
pub async fn list_task_runs(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Vec<TaskRunDto>>> {
    let runs = state.scheduled_tasks.runs(&principal, id.into()).await?;
    Ok(Json(runs.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/tasks/{id}/run",
    tag = "tasks",
    description = "Runs the command now, outside its schedule",
    params(("id" = Uuid, Path, description = "Task id")),
    responses(
        (status = 202, body = TaskRunDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn run_task(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<(StatusCode, Json<TaskRunDto>)> {
    let run = state
        .scheduled_tasks
        .run_now(actor(&principal, &client), id.into())
        .await?;
    Ok((StatusCode::ACCEPTED, Json(run.into())))
}

#[utoipa::path(
    get,
    path = "/api/v1/task-runs/{id}/log",
    tag = "tasks",
    description = "Reads the output of a run from a byte offset; requires the developer role",
    params(("id" = Uuid, Path, description = "Run id"), DeploymentLogQuery),
    responses(
        (status = 200, body = DeploymentLogDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope)
    )
)]
pub async fn task_run_log(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
    Query(query): Query<DeploymentLogQuery>,
) -> ApiResult<Json<DeploymentLogDto>> {
    let offset = query.offset.unwrap_or(0);
    let (run, chunk) = state
        .scheduled_tasks
        .log(&principal, id.into(), offset)
        .await?;
    Ok(Json(DeploymentLogDto::new(run.status, chunk)))
}

#[utoipa::path(
    post,
    path = "/api/v1/task-runs/{id}/cancel",
    tag = "tasks",
    description = "Stops a run; its processes get SIGTERM and, five seconds later, SIGKILL",
    params(("id" = Uuid, Path, description = "Run id")),
    responses(
        (status = 200, body = TaskRunDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn cancel_task_run(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<TaskRunDto>> {
    let run = state
        .scheduled_tasks
        .cancel(actor(&principal, &client), id.into())
        .await?;
    Ok(Json(run.into()))
}

#[derive(OpenApi)]
#[openapi(
    paths(
        list_tasks,
        create_task,
        update_task,
        delete_task,
        list_task_runs,
        run_task,
        task_run_log,
        cancel_task_run
    ),
    components(schemas(ScheduledTaskDto, ScheduledTaskRequest, TaskRunDto))
)]
pub(crate) struct TaskApi;

pub(crate) fn task_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/applications/{id}/tasks",
            get(list_tasks).post(create_task),
        )
        .route("/tasks/{id}", put(update_task).delete(delete_task))
        .route("/tasks/{id}/runs", get(list_task_runs))
        .route("/tasks/{id}/run", post(run_task))
        .route("/task-runs/{id}/log", get(task_run_log))
        .route("/task-runs/{id}/cancel", post(cancel_task_run))
}
