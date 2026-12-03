mod compose;
mod maintenance;
mod placement;
mod tags;
mod templates;

use axum::Router;
use axum::routing::{get, post, put};
use utoipa::OpenApi;

use crate::state::AppState;

#[derive(OpenApi)]
#[openapi(paths(
    compose::set_compose_trust,
    compose::get_compose_content,
    maintenance::set_domain_maintenance,
    placement::clone_application,
    placement::move_application,
    placement::clone_database,
    placement::move_database,
    tags::list_tags,
    tags::set_tags,
    tags::deploy_tag,
    templates::list_templates,
    templates::get_template,
    templates::install_template
))]
pub(crate) struct OrganizingApi;

pub(crate) fn organizing_routes() -> Router<AppState> {
    Router::new()
        .route("/templates", get(templates::list_templates))
        .route("/templates/{id}", get(templates::get_template))
        .route(
            "/environments/{id}/templates",
            post(templates::install_template),
        )
        .route("/tags", get(tags::list_tags))
        .route("/tags/{name}/deploy", post(tags::deploy_tag))
        .route("/applications/{id}/tags", put(tags::set_tags))
        .route(
            "/applications/{id}/clone",
            post(placement::clone_application),
        )
        .route("/applications/{id}/move", post(placement::move_application))
        .route("/databases/{id}/clone", post(placement::clone_database))
        .route("/databases/{id}/move", post(placement::move_database))
        .route(
            "/applications/{id}/compose-trust",
            put(compose::set_compose_trust),
        )
        .route(
            "/applications/{id}/compose-content",
            get(compose::get_compose_content),
        )
        .route(
            "/applications/{id}/domains/{domain_id}/maintenance",
            put(maintenance::set_domain_maintenance),
        )
}
