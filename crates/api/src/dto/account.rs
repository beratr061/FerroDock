use ferrodock_domain::auth::{OpenSession, PasswordChange};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::Password;

#[derive(Debug, Deserialize, ToSchema)]
pub struct RenameAccountRequest {
    pub name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ChangeEmailRequest {
    pub email: String,
    #[schema(value_type = String, format = Password)]
    pub password: Password,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ChangePasswordRequest {
    #[schema(value_type = String, format = Password)]
    pub current_password: Password,
    #[schema(value_type = String, format = Password)]
    pub new_password: Password,
}

impl From<ChangePasswordRequest> for PasswordChange {
    fn from(request: ChangePasswordRequest) -> Self {
        Self {
            current: request.current_password.into_inner(),
            new: request.new_password.into_inner(),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OpenSessionDto {
    pub id: Uuid,
    pub current: bool,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub last_seen_at: OffsetDateTime,
}

impl From<OpenSession> for OpenSessionDto {
    fn from(session: OpenSession) -> Self {
        Self {
            id: session.record.id.as_uuid(),
            current: session.current,
            ip_address: session.record.ip_address,
            user_agent: session.record.user_agent,
            created_at: session.record.created_at,
            last_seen_at: session.record.last_seen_at,
        }
    }
}
