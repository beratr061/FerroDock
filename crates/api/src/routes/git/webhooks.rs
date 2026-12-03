use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::actor;
use crate::dto::{CreatedWebhookDto, WebhookDto};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/applications/{id}/webhook",
    tag = "webhooks",
    description = "Shows whether push-to-deploy is on for an application and how its last delivery went",
    params(("id" = Uuid, Path, description = "Application id")),
    responses((status = 200, body = WebhookDto), (status = 404, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn get_webhook(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<WebhookDto>> {
    Ok(Json(
        state.webhooks.get(&principal, id.into()).await?.into(),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/applications/{id}/webhook",
    tag = "webhooks",
    description = "Turns on push-to-deploy, or replaces the secret if it is already on. The secret is returned only in this response",
    params(("id" = Uuid, Path, description = "Application id")),
    responses((status = 200, body = CreatedWebhookDto), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn rotate_webhook(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<CreatedWebhookDto>> {
    let (webhook, secret) = state
        .webhooks
        .rotate(actor(&principal, &client), id.into())
        .await?;
    Ok(Json(CreatedWebhookDto {
        webhook: Some(webhook).into(),
        secret,
    }))
}

#[utoipa::path(
    delete,
    path = "/api/v1/applications/{id}/webhook",
    tag = "webhooks",
    description = "Turns push-to-deploy off and forgets the secret",
    params(("id" = Uuid, Path, description = "Application id")),
    responses((status = 204), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope))
)]
pub async fn delete_webhook(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    state
        .webhooks
        .disable(actor(&principal, &client), id.into())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(OpenApi)]
#[openapi(
    paths(get_webhook, rotate_webhook, delete_webhook),
    components(schemas(WebhookDto, CreatedWebhookDto))
)]
pub(super) struct WebhookApi;

pub(super) fn webhook_routes() -> Router<AppState> {
    Router::new().route(
        "/applications/{id}/webhook",
        get(get_webhook).post(rotate_webhook).delete(delete_webhook),
    )
}
