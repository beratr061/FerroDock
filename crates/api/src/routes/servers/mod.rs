mod access;
mod keys;
mod maintenance;
mod registry;

use axum::Router;
use utoipa::OpenApi;

use crate::state::AppState;

pub(crate) use access::server_ref;

pub(crate) fn servers_document() -> utoipa::openapi::OpenApi {
    let mut document = registry::ServerApi::openapi();
    document.merge(maintenance::ServerMaintenanceApi::openapi());
    document.merge(keys::SshKeyApi::openapi());
    document.merge(access::PanelServerApi::openapi());
    document
}

pub(crate) fn server_routes() -> Router<AppState> {
    Router::new()
        .merge(registry::registry_routes())
        .merge(maintenance::maintenance_routes())
        .merge(keys::ssh_key_routes())
        .merge(access::panel_server_routes())
}
