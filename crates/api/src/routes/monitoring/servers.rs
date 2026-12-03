use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use ferrodock_domain::monitoring::Span;
use utoipa::OpenApi;

use super::super::{actor, server_ref};
use crate::dto::{MonitoringDto, MonitoringQuery, MonitoringSettingsDto, ReadingDto, SpanDto};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/servers/{server}/monitoring",
    tag = "monitoring",
    description = "Processor, memory, disk and network use of a server over the last 1h, 6h or 24h with the warning limits; values are averaged over step_seconds and kept for 24 hours",
    params(
        ("server" = String, Path, description = "Server id, or panel for the panel's own server"),
        MonitoringQuery
    ),
    responses(
        (status = 200, body = MonitoringDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope)
    )
)]
pub async fn get_monitoring(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(server): Path<String>,
    Query(query): Query<MonitoringQuery>,
) -> ApiResult<Json<MonitoringDto>> {
    let span = Span::from(query.span);
    let monitoring = state
        .monitoring
        .overview(&principal, server_ref(&server)?, span)
        .await?;
    Ok(Json(MonitoringDto::over(span, monitoring)))
}

#[utoipa::path(
    put,
    path = "/api/v1/servers/{server}/monitoring",
    tag = "monitoring",
    description = "Turns measuring on or off and sets the warning limits in percent; null turns a warning off. The disk limit of the panel's own server belongs to the cleanup settings. Requires the owner role",
    params(("server" = String, Path, description = "Server id, or panel for the panel's own server")),
    request_body = MonitoringSettingsDto,
    responses(
        (status = 204),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn set_monitoring(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(server): Path<String>,
    Json(settings): Json<MonitoringSettingsDto>,
) -> ApiResult<StatusCode> {
    state
        .monitoring
        .configure(
            actor(&principal, &client),
            server_ref(&server)?,
            settings.into(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(OpenApi)]
#[openapi(
    paths(get_monitoring, set_monitoring),
    components(schemas(MonitoringDto, MonitoringSettingsDto, ReadingDto, SpanDto))
)]
pub(super) struct ServerMonitoringApi;

pub(super) fn server_monitoring_routes() -> Router<AppState> {
    Router::new().route(
        "/servers/{server}/monitoring",
        get(get_monitoring).put(set_monitoring),
    )
}
