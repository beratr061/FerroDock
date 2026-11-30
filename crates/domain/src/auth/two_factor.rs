use ferrodock_core::crypto::SecretBox;
use ferrodock_core::{AppError, AppResult, Id};
use time::OffsetDateTime;
use zeroize::Zeroizing;

use super::model::Principal;
use super::service::{AuditContext, AuthService};
use super::totp::{
    SecondFactor, authenticator, matching_step, new_secret, parse_factor, qr_rows, recovery_codes,
    recovery_hash,
};

#[derive(Debug, Clone, Copy)]
pub struct TwoFactorStatus {
    pub enabled: bool,
    pub recovery_codes_left: i64,
}

#[derive(Debug)]
pub struct TotpEnrollment {
    pub secret: Zeroizing<String>,
    pub otpauth_url: Zeroizing<String>,
    pub qr_rows: Vec<String>,
}

fn code_rejected() -> AppError {
    AppError::unauthorized().with_param("reason", "TOTP_INVALID")
}

impl AuthService {
    fn secret_box(&self) -> AppResult<&SecretBox> {
        self.secrets
            .as_ref()
            .ok_or_else(|| AppError::internal("TOTP_UNAVAILABLE"))
    }

    fn interactive(principal: &Principal) -> AppResult<()> {
        principal
            .session_id
            .map(|_| ())
            .ok_or_else(AppError::forbidden)
    }

    pub async fn two_factor_status(&self, principal: &Principal) -> AppResult<TwoFactorStatus> {
        let state = self.repos.identity.totp_state(principal.user_id).await?;
        let left = self
            .repos
            .identity
            .recovery_codes_left(principal.user_id)
            .await?;
        Ok(TwoFactorStatus {
            enabled: state.enabled,
            recovery_codes_left: left,
        })
    }

    pub async fn begin_totp(
        &self,
        principal: &Principal,
        password: Zeroizing<String>,
        ip_address: Option<&str>,
    ) -> AppResult<TotpEnrollment> {
        Self::interactive(principal)?;
        self.confirm_password(principal, password, ip_address)
            .await?;
        let identity = &self.repos.identity;
        if identity.totp_state(principal.user_id).await?.enabled {
            return Err(AppError::conflict("TOTP_ALREADY_ENABLED"));
        }
        let user = identity
            .find_user(principal.user_id)
            .await?
            .ok_or_else(AppError::unauthorized)?;
        let secret = new_secret();
        let totp = authenticator(&secret, &user.email)?;
        let sealed = self.secret_box()?.encrypt(&secret)?;
        identity.set_totp_secret(user.id, Some(&sealed)).await?;
        let url = totp.to_url().map_err(|_| AppError::internal("TOTP_URL"))?;
        Ok(TotpEnrollment {
            secret: Zeroizing::new(totp.secret().to_base32()),
            qr_rows: qr_rows(&url)?,
            otpauth_url: Zeroizing::new(url),
        })
    }

    pub async fn enable_totp(
        &self,
        principal: &Principal,
        code: &str,
        ip_address: Option<&str>,
    ) -> AppResult<Vec<String>> {
        Self::interactive(principal)?;
        let state = self.repos.identity.totp_state(principal.user_id).await?;
        if state.enabled || state.secret_enc.is_none() {
            return Err(AppError::conflict("TOTP_NOT_PENDING"));
        }
        let Some(SecondFactor::Totp(code)) = parse_factor(code) else {
            return Err(code_rejected());
        };
        if !self.accept_totp(principal.user_id, &code).await? {
            return Err(code_rejected());
        }
        let codes = recovery_codes();
        let hashes = codes
            .iter()
            .map(|code| recovery_hash(&code.replace('-', "")))
            .collect();
        self.repos
            .identity
            .enable_totp(principal.user_id, hashes)
            .await?;
        self.audit_two_factor(principal, ip_address, "auth.totp_enabled")
            .await;
        Ok(codes)
    }

    pub async fn disable_totp(
        &self,
        principal: &Principal,
        password: Zeroizing<String>,
        ip_address: Option<&str>,
    ) -> AppResult<()> {
        Self::interactive(principal)?;
        self.confirm_password(principal, password, ip_address)
            .await?;
        self.repos
            .identity
            .set_totp_secret(principal.user_id, None)
            .await?;
        self.audit_two_factor(principal, ip_address, "auth.totp_disabled")
            .await;
        Ok(())
    }

    async fn accept_totp(&self, user_id: Id, code: &str) -> AppResult<bool> {
        let identity = &self.repos.identity;
        let Some(sealed) = identity.totp_state(user_id).await?.secret_enc else {
            return Ok(false);
        };
        let secret = self.secret_box()?.decrypt(&sealed)?;
        let totp = authenticator(&secret, "account")?;
        match matching_step(&totp, code, OffsetDateTime::now_utc()) {
            Some(step) => identity.accept_totp_step(user_id, step).await,
            None => Ok(false),
        }
    }

    pub(super) async fn verify_second_factor(&self, user_id: Id, input: &str) -> AppResult<bool> {
        match parse_factor(input) {
            Some(SecondFactor::Totp(code)) => self.accept_totp(user_id, &code).await,
            Some(SecondFactor::Recovery(code)) => {
                self.repos
                    .identity
                    .use_recovery_code(user_id, &recovery_hash(&code))
                    .await
            }
            None => Ok(false),
        }
    }

    async fn audit_two_factor(
        &self,
        principal: &Principal,
        ip_address: Option<&str>,
        action: &'static str,
    ) {
        let context = AuditContext {
            organization_id: Some(principal.organization_id),
            actor_id: Some(principal.user_id),
            ip_address,
        };
        self.audit(&context, action, "user", Some(principal.user_id))
            .await;
    }
}
