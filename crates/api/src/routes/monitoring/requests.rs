use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::actor;
use crate::dto::{
    LoggedRequestDto, RequestLogDto, RequestLogQuery, RequestLogRequest, StatusCountsDto,
};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/applications/{id}/requests",
    tag = "monitoring",
    description = "Recent requests the proxy handled for the domains of an application, newest first. Totals cover the kept log; the filters apply to the list only. Query strings are never recorded",
    params(("id" = Uuid, Path, description = "Application id"), RequestLogQuery),
    responses(
        (status = 200, body = RequestLogDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope)
    )
)]
pub async fn list_requests(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
    Query(query): Query<RequestLogQuery>,
) -> ApiResult<Json<RequestLogDto>> {
    let log = state
        .domains
        .requests(&principal, id.into(), &query.into())
        .await?;
    Ok(Json(log.into()))
}

#[utoipa::path(
    put,
    path = "/api/v1/applications/{id}/requests",
    tag = "monitoring",
    description = "Starts or stops recording the requests to the domains of an application",
    params(("id" = Uuid, Path, description = "Application id")),
    request_body = RequestLogRequest,
    responses(
        (status = 204),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn set_request_log(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<RequestLogRequest>,
) -> ApiResult<StatusCode> {
    state
        .domains
        .set_request_log(actor(&principal, &client), id.into(), request.enabled)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(OpenApi)]
#[openapi(
    paths(list_requests, set_request_log),
    components(schemas(LoggedRequestDto, RequestLogDto, RequestLogRequest, StatusCountsDto))
)]
pub(super) struct RequestLogApi;

pub(super) fn request_log_routes() -> Router<AppState> {
    Router::new().route(
        "/applications/{id}/requests",
        get(list_requests).put(set_request_log),
    )
}
