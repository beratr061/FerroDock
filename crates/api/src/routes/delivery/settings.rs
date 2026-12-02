use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use super::super::actor;
use crate::dto::DeploySettingsDto;
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/applications/{id}/deploy-settings",
    tag = "deployments",
    description = "Reads the watch paths, deploy commands and drain time of an application",
    params(("id" = Uuid, Path, description = "Application id")),
    responses((status = 200, body = DeploySettingsDto), (status = 404, body = ErrorEnvelope))
)]
pub async fn get_deploy_settings(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<DeploySettingsDto>> {
    let settings = state.deployments.settings(&principal, id.into()).await?;
    Ok(Json(settings.into()))
}

#[utoipa::path(
    put,
    path = "/api/v1/applications/{id}/deploy-settings",
    tag = "deployments",
    description = "Replaces the deploy rules. Pushes deploy only when a changed file matches watch_paths (globs, ! excludes, the last match wins). The pre-deploy command runs in a one-off container of the new image and stops the deployment when it fails; the post-deploy command runs in the live container and never does",
    params(("id" = Uuid, Path, description = "Application id")),
    request_body = DeploySettingsDto,
    responses(
        (status = 200, body = DeploySettingsDto),
        (status = 403, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn replace_deploy_settings(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<DeploySettingsDto>,
) -> ApiResult<Json<DeploySettingsDto>> {
    let settings = state
        .deployments
        .replace_settings(actor(&principal, &client), id.into(), request.into())
        .await?;
    Ok(Json(settings.into()))
}
