use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum_extra::extract::CookieJar;
use ferrodock_domain::auth::SecondFactorInput;
use utoipa::OpenApi;

use crate::dto::{
    MeResponse, PasswordConfirmation, RecoveryCodesDto, SecondFactorRequest, TotpChallengeDto,
    TotpCodeRequest, TotpEnrollmentDto, TwoFactorStatusDto,
};
use crate::error::{ApiResult, ErrorEnvelope};
use crate::extract::{Auth, ClientMeta};
use crate::session_cookie;
use crate::state::AppState;

#[utoipa::path(
    post,
    path = "/api/v1/auth/sign-in/totp",
    tag = "auth",
    description = "Finishes a sign-in that answered 202 with a challenge, using a 6-digit authenticator code or an unused recovery code, and sets the session cookie",
    request_body = SecondFactorRequest,
    responses((status = 200, body = MeResponse), (status = 401, body = ErrorEnvelope))
)]
pub async fn complete_second_factor(
    State(state): State<AppState>,
    client: ClientMeta,
    jar: CookieJar,
    Json(request): Json<SecondFactorRequest>,
) -> ApiResult<(CookieJar, Json<MeResponse>)> {
    let input = SecondFactorInput {
        challenge: request.challenge.into_inner(),
        code: request.code.into_inner(),
        ip_address: client.ip_address,
        user_agent: client.user_agent,
    };
    let signed_in = state.auth.complete_second_factor(input).await?;
    let secure = state.settings.secure_cookies;
    let cookie = session_cookie::issue(&signed_in.token, signed_in.expires_at, secure);
    Ok((jar.add(cookie), Json(signed_in.user.into())))
}

#[utoipa::path(
    get,
    path = "/api/v1/auth/totp",
    tag = "auth",
    description = "Reports whether two-factor sign-in is on for the current user and how many recovery codes are left",
    responses((status = 200, body = TwoFactorStatusDto), (status = 401, body = ErrorEnvelope))
)]
pub async fn two_factor_status(
    State(state): State<AppState>,
    Auth(principal): Auth,
) -> ApiResult<Json<TwoFactorStatusDto>> {
    Ok(Json(state.auth.two_factor_status(&principal).await?.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/totp/setup",
    tag = "auth",
    description = "Starts authenticator enrollment after re-checking the password; returns the secret and otpauth URL. Nothing changes at sign-in until a code is confirmed",
    request_body = PasswordConfirmation,
    responses(
        (status = 200, body = TotpEnrollmentDto),
        (status = 403, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn begin_totp(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<PasswordConfirmation>,
) -> ApiResult<Json<TotpEnrollmentDto>> {
    let password = request.password.into_inner();
    let ip = client.ip_address.as_deref();
    let enrollment = state.auth.begin_totp(&principal, password, ip).await?;
    Ok(Json(enrollment.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/totp/enable",
    tag = "auth",
    description = "Confirms enrollment with a current code, turns two-factor sign-in on and returns ten single-use recovery codes that are never shown again",
    request_body = TotpCodeRequest,
    responses(
        (status = 200, body = RecoveryCodesDto),
        (status = 401, body = ErrorEnvelope),
        (status = 409, body = ErrorEnvelope)
    )
)]
pub async fn enable_totp(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<TotpCodeRequest>,
) -> ApiResult<Json<RecoveryCodesDto>> {
    let ip = client.ip_address.as_deref();
    let codes = state
        .auth
        .enable_totp(&principal, &request.code, ip)
        .await?;
    Ok(Json(RecoveryCodesDto { codes }))
}

#[utoipa::path(
    post,
    path = "/api/v1/auth/totp/disable",
    tag = "auth",
    description = "Turns two-factor sign-in off after re-checking the password and deletes the recovery codes",
    request_body = PasswordConfirmation,
    responses((status = 204), (status = 403, body = ErrorEnvelope))
)]
pub async fn disable_totp(
    State(state): State<AppState>,
    Auth(principal): Auth,
    client: ClientMeta,
    Json(request): Json<PasswordConfirmation>,
) -> ApiResult<StatusCode> {
    let password = request.password.into_inner();
    let ip = client.ip_address.as_deref();
    state.auth.disable_totp(&principal, password, ip).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(OpenApi)]
#[openapi(
    paths(
        complete_second_factor,
        two_factor_status,
        begin_totp,
        enable_totp,
        disable_totp
    ),
    components(schemas(
        TotpChallengeDto,
        SecondFactorRequest,
        TwoFactorStatusDto,
        PasswordConfirmation,
        TotpEnrollmentDto,
        TotpCodeRequest,
        RecoveryCodesDto
    ))
)]
pub(crate) struct TwoFactorApi;
