use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use crate::dto::{ApplicationDto, InstallTemplateRequest, TemplateDetailDto, TemplateDto};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::routes::actor;
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/templates",
    tag = "templates",
    description = "Lists the service templates of the configured catalogue; the catalogue is downloaded at most once a day",
    responses((status = 200, body = Vec<TemplateDto>), (status = 422, body = ErrorEnvelope))
)]
pub async fn list_templates(
    State(state): State<AppState>,
    Auth(_principal): Auth,
) -> ApiResult<Json<Vec<TemplateDto>>> {
    let templates = state.templates.list().await?;
    Ok(Json(templates.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    get,
    path = "/api/v1/templates/{id}",
    tag = "templates",
    description = "Returns a template's compose file with the addresses and settings it asks for",
    params(("id" = String, Path, description = "Template id")),
    responses((status = 200, body = TemplateDetailDto), (status = 404, body = ErrorEnvelope))
)]
pub async fn get_template(
    State(state): State<AppState>,
    Auth(_principal): Auth,
    Path(id): Path<String>,
) -> ApiResult<Json<TemplateDetailDto>> {
    Ok(Json(state.templates.get(&id).await?.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/environments/{id}/templates",
    tag = "templates",
    description = "Creates an application from a template, adds its domains and settings and queues the first deployment. An address without a host gets a free sslip.io name when the server's public address is known. Requires the developer role",
    params(("id" = Uuid, Path, description = "Environment id")),
    request_body = InstallTemplateRequest,
    responses(
        (status = 201, body = ApplicationDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn install_template(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<InstallTemplateRequest>,
) -> ApiResult<(StatusCode, Json<ApplicationDto>)> {
    let application = state
        .templates
        .install(actor(&principal, &client), id.into(), request.into())
        .await?;
    Ok((StatusCode::CREATED, Json(application.into())))
}
