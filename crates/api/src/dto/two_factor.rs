use ferrodock_domain::auth::{TotpChallenge, TotpEnrollment, TwoFactorStatus};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::Password;

#[derive(Debug, Serialize, ToSchema)]
pub struct TotpChallengeDto {
    pub totp_required: bool,
    pub challenge: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub expires_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SecondFactorRequest {
    #[schema(value_type = String, format = Password)]
    pub challenge: Password,
    #[schema(value_type = String, format = Password)]
    pub code: Password,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TwoFactorStatusDto {
    pub enabled: bool,
    pub recovery_codes_left: i64,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct PasswordConfirmation {
    #[schema(value_type = String, format = Password)]
    pub password: Password,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TotpEnrollmentDto {
    pub secret: String,
    pub otpauth_url: String,
    pub qr_rows: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TotpCodeRequest {
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RecoveryCodesDto {
    pub codes: Vec<String>,
}

impl From<TotpChallenge> for TotpChallengeDto {
    fn from(challenge: TotpChallenge) -> Self {
        Self {
            totp_required: true,
            challenge: challenge.token.to_string(),
            expires_at: challenge.expires_at,
        }
    }
}

impl From<TwoFactorStatus> for TwoFactorStatusDto {
    fn from(status: TwoFactorStatus) -> Self {
        Self {
            enabled: status.enabled,
            recovery_codes_left: status.recovery_codes_left,
        }
    }
}

impl From<TotpEnrollment> for TotpEnrollmentDto {
    fn from(enrollment: TotpEnrollment) -> Self {
        Self {
            secret: enrollment.secret.to_string(),
            otpauth_url: enrollment.otpauth_url.to_string(),
            qr_rows: enrollment.qr_rows,
        }
    }
}
