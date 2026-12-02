mod cleanup;
mod notifications;
mod scheduled_tasks;

use axum::Router;
use utoipa::OpenApi;

use crate::state::AppState;

pub(crate) fn operations_document() -> utoipa::openapi::OpenApi {
    let mut document = notifications::NotificationApi::openapi();
    document.merge(scheduled_tasks::TaskApi::openapi());
    document.merge(cleanup::CleanupApi::openapi());
    document
}

pub(crate) fn operations_routes() -> Router<AppState> {
    Router::new()
        .merge(notifications::notification_routes())
        .merge(cleanup::cleanup_routes())
        .merge(scheduled_tasks::task_routes())
}
