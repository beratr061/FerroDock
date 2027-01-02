use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;

use super::actor;
use crate::dto::{
    ApplicationActionRequest, RecentDeploymentDto, RecentDeploymentsQuery, ServiceDto,
};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/services",
    tag = "overview",
    description = "Every application and database the caller can reach, with its current state. source is git, image or compose for an application and the engine for a database; detail is the repository or image, or the engine version; address belongs to the first enabled domain. The state is unknown while its server cannot be reached. Previews are not listed",
    responses((status = 200, body = Vec<ServiceDto>), (status = 401, body = ErrorEnvelope))
)]
pub async fn list_services(
    State(state): State<AppState>,
    Auth(principal): Auth,
) -> ApiResult<Json<Vec<ServiceDto>>> {
    let services = state.overview.services(&principal).await?;
    Ok(Json(services.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    get,
    path = "/api/v1/deployments",
    tag = "overview",
    description = "The latest deployments of every application the caller can reach, newest first. Previews are not listed",
    params(RecentDeploymentsQuery),
    responses((status = 200, body = Vec<RecentDeploymentDto>), (status = 401, body = ErrorEnvelope))
)]
pub async fn recent_deployments(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Query(query): Query<RecentDeploymentsQuery>,
) -> ApiResult<Json<Vec<RecentDeploymentDto>>> {
    let recent = state
        .overview
        .recent_deployments(&principal, query.limit)
        .await?;
    Ok(Json(recent.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/applications/{id}/actions",
    tag = "applications",
    description = "Starts, stops or restarts the deployed containers of an application without a new deployment; requires the developer role. Refused while a deployment is queued or running",
    params(("id" = Uuid, Path, description = "Application id")),
    request_body = ApplicationActionRequest,
    responses(
        (status = 204),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn application_action(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<ApplicationActionRequest>,
) -> ApiResult<StatusCode> {
    state
        .applications
        .act(actor(&principal, &client), id.into(), request.action.into())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(OpenApi)]
#[openapi(paths(list_services, recent_deployments, application_action))]
pub(crate) struct OverviewApi;

pub(super) fn overview_routes() -> Router<AppState> {
    Router::new()
        .route("/services", get(list_services))
        .route("/deployments", get(recent_deployments))
        .route("/applications/{id}/actions", post(application_action))
}
