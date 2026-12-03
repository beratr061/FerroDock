mod connections;
mod github;
mod incoming;
mod previews;
mod repository_hooks;
mod webhooks;

use axum::Router;
use utoipa::OpenApi;

use crate::state::AppState;

pub(crate) fn git_document() -> utoipa::openapi::OpenApi {
    let mut document = connections::ConnectionApi::openapi();
    document.merge(github::GithubApi::openapi());
    document.merge(repository_hooks::RepositoryHookApi::openapi());
    document.merge(webhooks::WebhookApi::openapi());
    document.merge(incoming::IncomingWebhookApi::openapi());
    document.merge(previews::PreviewApi::openapi());
    document
}

pub(crate) fn git_routes(trust_forwarded: bool) -> Router<AppState> {
    Router::new()
        .merge(connections::connection_routes())
        .merge(github::github_routes())
        .merge(repository_hooks::repository_hook_routes())
        .merge(webhooks::webhook_routes())
        .merge(incoming::incoming_webhook_routes(trust_forwarded))
        .merge(previews::preview_routes())
}
