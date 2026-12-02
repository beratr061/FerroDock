use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use utoipa::OpenApi;

use super::super::actor;
use crate::dto::{
    CleanupOverviewDto, CleanupRequest, CleanupRunDto, CleanupScopeDto, CleanupSettingsRequest,
    CleanupTriggerDto, DiskUsageDto,
};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/system/cleanup",
    tag = "system",
    description = "Returns the Docker cleanup policy, disk usage of the server and the latest runs; requires the owner role",
    responses((status = 200, body = CleanupOverviewDto), (status = 403, body = ErrorEnvelope))
)]
pub async fn cleanup_overview(
    State(state): State<AppState>,
    Auth(principal): Auth,
) -> ApiResult<Json<CleanupOverviewDto>> {
    Ok(Json(state.cleanup.overview(&principal).await?.into()))
}

#[utoipa::path(
    put,
    path = "/api/v1/system/cleanup",
    tag = "system",
    description = "Replaces the cleanup policy. A disk alert is sent from disk_percent on; clean_when_full also starts a cleanup then, at most once every six hours",
    request_body = CleanupSettingsRequest,
    responses(
        (status = 200, body = CleanupOverviewDto),
        (status = 403, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn configure_cleanup(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<CleanupSettingsRequest>,
) -> ApiResult<Json<CleanupOverviewDto>> {
    state
        .cleanup
        .configure(actor(&principal, &client), request.into())
        .await?;
    Ok(Json(state.cleanup.overview(&principal).await?.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/system/cleanup/run",
    tag = "system",
    description = "Starts a cleanup. It waits until running deployments, backups and database jobs end, and never removes FerroDock's own containers, networks, named volumes or images kept for rollback",
    request_body = CleanupRequest,
    responses(
        (status = 202),
        (status = 403, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn run_cleanup(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<CleanupRequest>,
) -> ApiResult<StatusCode> {
    state
        .cleanup
        .run_now(actor(&principal, &client), &request.scopes())
        .await?;
    Ok(StatusCode::ACCEPTED)
}

#[derive(OpenApi)]
#[openapi(
    paths(cleanup_overview, configure_cleanup, run_cleanup),
    components(schemas(
        CleanupOverviewDto,
        CleanupRequest,
        CleanupRunDto,
        CleanupScopeDto,
        CleanupSettingsRequest,
        CleanupTriggerDto,
        DiskUsageDto
    ))
)]
pub(crate) struct CleanupApi;

pub(crate) fn cleanup_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/system/cleanup",
            get(cleanup_overview).put(configure_cleanup),
        )
        .route("/system/cleanup/run", post(run_cleanup))
}
