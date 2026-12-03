use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use ferrodock_domain::webhooks::Delivery;
use utoipa::OpenApi;
use uuid::Uuid;

use super::super::limited;
use crate::dto::{ConnectedDeliveryDto, WebhookDeliveryDto};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::rate_limit::{credential_limiter, delivery_limiter};
use crate::state::AppState;

const EVENT_HEADERS: [&str; 5] = [
    "x-github-event",
    "x-event-key",
    "x-gitea-event",
    "x-forgejo-event",
    "x-gitlab-event",
];

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn delivery<'a>(headers: &'a HeaderMap, body: &'a [u8]) -> Delivery<'a> {
    Delivery {
        event: EVENT_HEADERS.iter().find_map(|name| header(headers, name)),
        hub_signature: header(headers, "x-hub-signature-256").or_else(|| {
            header(headers, "x-hub-signature").filter(|value| value.starts_with("sha256="))
        }),
        gitea_signature: header(headers, "x-gitea-signature"),
        gitlab_token: header(headers, "x-gitlab-token"),
        body,
    }
}

#[utoipa::path(
    post,
    path = "/api/v1/webhooks/{id}",
    tag = "webhooks",
    description = "Receives push events from GitHub, GitLab, Bitbucket, Gitea or Forgejo. GitHub, Bitbucket, Gitea and Forgejo sign the body with the secret (X-Hub-Signature-256, X-Hub-Signature with sha256= or X-Gitea-Signature); GitLab sends it as X-Gitlab-Token. A push of the branch or tag the application follows queues a deployment; other events are acknowledged and ignored",
    params(("id" = Uuid, Path, description = "Application id")),
    request_body(content = String, content_type = "application/json"),
    responses((status = 202, body = WebhookDeliveryDto), (status = 401, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn receive_webhook(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<(StatusCode, Json<WebhookDeliveryDto>)> {
    let outcome = state
        .webhooks
        .receive(id.into(), delivery(&headers, &body))
        .await?;
    Ok((StatusCode::ACCEPTED, Json(outcome.into())))
}

#[utoipa::path(
    post,
    path = "/api/v1/webhooks/git/{id}",
    tag = "webhooks",
    description = "Receives push and pull request events of every repository behind a Git connection, signed with the connection's own secret",
    params(("id" = Uuid, Path, description = "Connection id")),
    request_body(content = String, content_type = "application/json"),
    responses((status = 202, body = Vec<ConnectedDeliveryDto>), (status = 401, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn receive_connected_webhook(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<(StatusCode, Json<Vec<ConnectedDeliveryDto>>)> {
    let outcomes = state
        .connected_webhooks
        .receive(id.into(), delivery(&headers, &body))
        .await?;
    let outcomes = outcomes.into_iter().map(Into::into).collect();
    Ok((StatusCode::ACCEPTED, Json(outcomes)))
}

#[utoipa::path(
    post,
    path = "/api/v1/webhooks/images/{id}/{token}",
    tag = "webhooks",
    description = "Receives image push events from Docker Hub, GitHub Container Registry or any registry that can call a URL. The secret is part of the address because registries cannot sign their requests. When the event names a tag, only the application's own tag queues a deployment",
    params(
        ("id" = Uuid, Path, description = "Application id"),
        ("token" = String, Path, description = "Webhook secret")
    ),
    request_body(content = String, content_type = "application/json"),
    responses((status = 202, body = WebhookDeliveryDto), (status = 401, body = ErrorEnvelope), (status = 422, body = ErrorEnvelope))
)]
pub async fn receive_image_webhook(
    State(state): State<AppState>,
    Path((id, token)): Path<(Uuid, String)>,
    body: Bytes,
) -> ApiResult<(StatusCode, Json<WebhookDeliveryDto>)> {
    let outcome = state
        .webhooks
        .receive_image(id.into(), &token, &body)
        .await?;
    Ok((StatusCode::ACCEPTED, Json(outcome.into())))
}

#[derive(OpenApi)]
#[openapi(
    paths(receive_webhook, receive_connected_webhook, receive_image_webhook),
    components(schemas(ConnectedDeliveryDto, WebhookDeliveryDto))
)]
pub(super) struct IncomingWebhookApi;

pub(super) fn incoming_webhook_routes(trust_forwarded: bool) -> Router<AppState> {
    let guarded = credential_limiter(trust_forwarded);
    let busy = delivery_limiter(trust_forwarded);
    Router::new()
        .route(
            "/webhooks/{id}",
            limited(post(receive_webhook), guarded.as_ref()),
        )
        .route(
            "/webhooks/git/{id}",
            limited(post(receive_connected_webhook), busy.as_ref()),
        )
        .route(
            "/webhooks/images/{id}/{token}",
            limited(post(receive_image_webhook), guarded.as_ref()),
        )
}
