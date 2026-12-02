mod notifications;

use axum::Router;
use utoipa::OpenApi;

use crate::state::AppState;

pub(crate) fn operations_document() -> utoipa::openapi::OpenApi {
    notifications::NotificationApi::openapi()
}

pub(crate) fn operations_routes() -> Router<AppState> {
    notifications::notification_routes()
}
