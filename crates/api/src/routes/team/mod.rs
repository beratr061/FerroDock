mod invitations;
mod members;
mod organizations;

use axum::Router;
use utoipa::OpenApi;

use super::account::AccountApi;
use super::two_factor::TwoFactorApi;
use crate::rate_limit::CredentialLimiter;
use crate::state::AppState;

pub(crate) fn team_document() -> utoipa::openapi::OpenApi {
    let mut document = TwoFactorApi::openapi();
    document.merge(AccountApi::openapi());
    document.merge(members::MemberApi::openapi());
    document.merge(invitations::InvitationApi::openapi());
    document.merge(organizations::OrganizationApi::openapi());
    document
}

pub(crate) fn team_routes(limiter: Option<&CredentialLimiter>) -> Router<AppState> {
    Router::new()
        .merge(members::member_routes())
        .merge(invitations::invitation_routes(limiter))
        .merge(organizations::organization_routes(limiter))
}
