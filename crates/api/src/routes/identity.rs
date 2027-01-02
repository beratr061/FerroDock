use axum::Router;
use axum::routing::{get, post};

use super::{account, auth, limited, setup, two_factor};
use crate::rate_limit::CredentialLimiter;
use crate::state::AppState;

pub(crate) fn identity_routes(limiter: Option<&CredentialLimiter>) -> Router<AppState> {
    Router::new()
        .merge(account::account_routes(limiter))
        .route(
            "/setup",
            get(setup::status).merge(limited(post(setup::complete), limiter)),
        )
        .route("/auth/sign-in", limited(post(auth::sign_in), limiter))
        .route(
            "/auth/sign-in/totp",
            limited(post(two_factor::complete_second_factor), limiter),
        )
        .route("/auth/sign-out", post(auth::sign_out))
        .route("/auth/me", get(auth::me))
        .route("/auth/totp", get(two_factor::two_factor_status))
        .route(
            "/auth/totp/setup",
            limited(post(two_factor::begin_totp), limiter),
        )
        .route(
            "/auth/totp/enable",
            limited(post(two_factor::enable_totp), limiter),
        )
        .route(
            "/auth/totp/disable",
            limited(post(two_factor::disable_totp), limiter),
        )
}
