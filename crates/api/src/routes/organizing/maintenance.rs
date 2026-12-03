use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use crate::dto::{DomainDto, MaintenanceRequest};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::routes::actor;
use crate::state::AppState;

#[utoipa::path(
    put,
    path = "/api/v1/applications/{id}/domains/{domain_id}/maintenance",
    tag = "domains",
    description = "Shows a maintenance page with status 503 on a domain instead of the application, or ends it; requires the developer role",
    params(
        ("id" = Uuid, Path, description = "Application id"),
        ("domain_id" = Uuid, Path, description = "Domain id")
    ),
    request_body = MaintenanceRequest,
    responses(
        (status = 200, body = DomainDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn set_domain_maintenance(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path((id, domain_id)): Path<(Uuid, Uuid)>,
    Json(request): Json<MaintenanceRequest>,
) -> ApiResult<Json<DomainDto>> {
    let ids = (id.into(), domain_id.into());
    let domain = state
        .domains
        .set_maintenance(actor(&principal, &client), ids, request.on)
        .await?;
    Ok(Json(domain.into()))
}
