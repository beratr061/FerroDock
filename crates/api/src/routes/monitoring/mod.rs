mod containers;
mod requests;
mod servers;

use axum::Router;
use utoipa::OpenApi;

use crate::state::AppState;

pub(crate) fn monitoring_document() -> utoipa::openapi::OpenApi {
    let mut document = servers::ServerMonitoringApi::openapi();
    document.merge(containers::ContainerStatsApi::openapi());
    document.merge(requests::RequestLogApi::openapi());
    document
}

pub(crate) fn monitoring_routes() -> Router<AppState> {
    Router::new()
        .merge(servers::server_monitoring_routes())
        .merge(containers::container_stats_routes())
        .merge(requests::request_log_routes())
}
