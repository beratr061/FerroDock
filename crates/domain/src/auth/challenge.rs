use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::records::NewChallenge;
use time::{Duration, OffsetDateTime};
use zeroize::Zeroizing;

use super::service::AuthService;
use super::sessions::SignedIn;
use super::throttle::source_key;
use super::tokens;

const CHALLENGE_TTL: Duration = Duration::minutes(5);

#[derive(Debug)]
pub struct TotpChallenge {
    pub token: Zeroizing<String>,
    pub expires_at: OffsetDateTime,
}

#[derive(Debug)]
pub enum SignInOutcome {
    Signed(SignedIn),
    TotpRequired(TotpChallenge),
}

#[derive(Debug)]
pub struct SecondFactorInput {
    pub challenge: Zeroizing<String>,
    pub code: Zeroizing<String>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
}

fn rejected(reason: &'static str) -> AppError {
    AppError::unauthorized().with_param("reason", reason)
}

impl AuthService {
    pub(super) async fn open_challenge(
        &self,
        user_id: Id,
        organization_id: Id,
        client: (Option<String>, Option<String>),
    ) -> AppResult<TotpChallenge> {
        let token = tokens::new_session_token();
        let expires_at = OffsetDateTime::now_utc() + CHALLENGE_TTL;
        let (ip_address, user_agent) = client;
        let challenge = NewChallenge {
            id: Id::new(),
            user_id,
            organization_id,
            token_hash: tokens::digest(&token),
            ip_address,
            user_agent,
            expires_at,
        };
        self.repos.sessions.create_challenge(challenge).await?;
        Ok(TotpChallenge { token, expires_at })
    }

    pub async fn complete_second_factor(&self, input: SecondFactorInput) -> AppResult<SignedIn> {
        let now = OffsetDateTime::now_utc();
        let sessions = &self.repos.sessions;
        let challenge = sessions
            .find_challenge(&tokens::digest(&input.challenge), now)
            .await?
            .ok_or_else(|| rejected("CHALLENGE_EXPIRED"))?;
        let source = source_key(input.ip_address.as_deref());
        if self.is_throttled(challenge.user_id, source).await? {
            return Err(rejected("TOTP_INVALID"));
        }
        if !self
            .verify_second_factor(challenge.user_id, &input.code)
            .await?
        {
            self.record_login_failure(challenge.user_id, source).await?;
            return Err(rejected("TOTP_INVALID"));
        }
        self.clear_login_failures(challenge.user_id, source).await?;
        sessions.delete_challenge(challenge.id).await?;
        self.start_session(
            challenge.user_id,
            challenge.organization_id,
            input.ip_address,
            input.user_agent,
        )
        .await
    }
}
