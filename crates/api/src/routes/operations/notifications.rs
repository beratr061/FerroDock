use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::actor;
use crate::dto::{
    ChannelSettingsDto, EmailSecurityDto, EmailSettingsDto, NotificationChannelDto,
    NotificationChannelRequest, NotificationLanguageDto,
};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/notification-channels",
    tag = "notifications",
    description = "Lists where notifications are sent; secrets are never returned. Requires the admin role",
    responses((status = 200, body = Vec<NotificationChannelDto>), (status = 403, body = ErrorEnvelope))
)]
pub async fn list_notification_channels(
    State(state): State<AppState>,
    Auth(principal): Auth,
) -> ApiResult<Json<Vec<NotificationChannelDto>>> {
    let channels = state.notifications.list(&principal).await?;
    Ok(Json(channels.into_iter().map(Into::into).collect()))
}

#[utoipa::path(
    post,
    path = "/api/v1/notification-channels",
    tag = "notifications",
    description = "Adds a channel. The secret is the webhook URL for Slack and Discord, the bot token for Telegram, the app token for Gotify, the SMTP password for e-mail, an optional access token for ntfy and an optional HMAC-SHA256 signing secret for webhooks (X-FerroDock-Signature)",
    request_body = NotificationChannelRequest,
    responses(
        (status = 201, body = NotificationChannelDto),
        (status = 403, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn create_notification_channel(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<NotificationChannelRequest>,
) -> ApiResult<(StatusCode, Json<NotificationChannelDto>)> {
    let channel = state
        .notifications
        .create(actor(&principal, &client), request.try_into()?)
        .await?;
    Ok((StatusCode::CREATED, Json(channel.into())))
}

#[utoipa::path(
    put,
    path = "/api/v1/notification-channels/{id}",
    tag = "notifications",
    description = "Replaces a channel. Leaving the secret out keeps the stored one, unless the channel now points at another server; an empty secret removes it",
    params(("id" = Uuid, Path, description = "Channel id")),
    request_body = NotificationChannelRequest,
    responses(
        (status = 200, body = NotificationChannelDto),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope)
    )
)]
pub async fn update_notification_channel(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
    Json(request): Json<NotificationChannelRequest>,
) -> ApiResult<Json<NotificationChannelDto>> {
    let channel = state
        .notifications
        .update(actor(&principal, &client), id.into(), request.try_into()?)
        .await?;
    Ok(Json(channel.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/notification-channels/{id}",
    tag = "notifications",
    description = "Removes a channel; requires the admin role",
    params(("id" = Uuid, Path, description = "Channel id")),
    responses((status = 204), (status = 403, body = ErrorEnvelope), (status = 404, body = ErrorEnvelope))
)]
pub async fn delete_notification_channel(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    state
        .notifications
        .delete(actor(&principal, &client), id.into())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/notification-channels/{id}/test",
    tag = "notifications",
    description = "Sends a test message through the channel and reports whether it was accepted",
    params(("id" = Uuid, Path, description = "Channel id")),
    responses(
        (status = 204),
        (status = 403, body = ErrorEnvelope),
        (status = 404, body = ErrorEnvelope),
        (status = 422, body = ErrorEnvelope),
        (status = 503, body = ErrorEnvelope)
    )
)]
pub async fn test_notification_channel(
    State(state): State<AppState>,
    Auth(principal): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    state.notifications.send_test(&principal, id.into()).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(OpenApi)]
#[openapi(
    paths(
        list_notification_channels,
        create_notification_channel,
        update_notification_channel,
        delete_notification_channel,
        test_notification_channel
    ),
    components(schemas(
        ChannelSettingsDto,
        EmailSecurityDto,
        EmailSettingsDto,
        NotificationChannelDto,
        NotificationChannelRequest,
        NotificationLanguageDto
    ))
)]
pub(crate) struct NotificationApi;

pub(crate) fn notification_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/notification-channels",
            get(list_notification_channels).post(create_notification_channel),
        )
        .route(
            "/notification-channels/{id}",
            put(update_notification_channel).delete(delete_notification_channel),
        )
        .route(
            "/notification-channels/{id}/test",
            post(test_notification_channel),
        )
}
