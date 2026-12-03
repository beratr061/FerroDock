use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get};
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::actor;
use crate::dto::{PreviewDto, PreviewSettingsDto};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/applications/{id}/previews",
    tag = "previews",
    description = "Lists the running previews of pull requests, newest first",
    params(("id" = Uuid, Path, description = "Application id")),
    responses((status = 200, body = Vec<PreviewDto>), (status = 404, body = ErrorEnvelope))
)]
pub async fn list_previews(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Vec<PreviewDto>>> {
    let previews = state.previews.list(&principal, id.into()).await?;
    Ok(Json(previews.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    get,
    path = "/api/v1/applications/{id}/preview-settings",
    tag = "previews",
    description = "Shows how pull requests of this application are previewed",
    params(("id" = Uuid, Path, description = "Application id")),
    responses((status = 200, body = PreviewSettingsDto), (status = 404, body = ErrorEnvelope))
)]
pub async fn get_preview_settings(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<PreviewSettingsDto>> {
    let settings = state.previews.settings(&principal, id.into()).await?;
    Ok(Json(settings.into()))
}

#[utoipa::path(
    put,
    path = "/api/v1/applications/{id}/preview-settings",
    tag = "previews",
    description = "Changes how pull requests are previewed. The host pattern must contain {{pr}} and may contain {{app}}; without a pattern an sslip.io address is used. Pull requests from forks are never deployed",
    params(("id" = Uuid, Path, description = "Application id")),
    request_body = PreviewSettingsDto,
    responses((status = 200, body = PreviewSettingsDto), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn replace_preview_settings(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<PreviewSettingsDto>,
) -> ApiResult<Json<PreviewSettingsDto>> {
    let settings = state
        .previews
        .replace_settings(actor(&principal, &client), id.into(), request.into())
        .await?;
    Ok(Json(settings.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/previews/{id}",
    tag = "previews",
    description = "Stops a preview and deletes its containers and volumes in the background",
    params(("id" = Uuid, Path, description = "Application id of the preview")),
    responses((status = 202), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope))
)]
pub async fn remove_preview(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    state
        .previews
        .remove(actor(&principal, &client), id.into())
        .await?;
    Ok(StatusCode::ACCEPTED)
}

#[derive(OpenApi)]
#[openapi(
    paths(
        list_previews,
        get_preview_settings,
        replace_preview_settings,
        remove_preview
    ),
    components(schemas(PreviewDto, PreviewSettingsDto))
)]
pub(super) struct PreviewApi;

pub(super) fn preview_routes() -> Router<AppState> {
    Router::new()
        .route("/applications/{id}/previews", get(list_previews))
        .route(
            "/applications/{id}/preview-settings",
            get(get_preview_settings).put(replace_preview_settings),
        )
        .route("/previews/{id}", delete(remove_preview))
}
