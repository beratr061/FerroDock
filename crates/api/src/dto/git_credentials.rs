use ferrodock_domain::applications::{GitCredentialInput, GitCredentialStatus};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::Password;

#[derive(Debug, Serialize, ToSchema)]
pub struct GitCredentialDto {
    pub configured: bool,
    pub username: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct GitCredentialRequest {
    #[schema(example = "x-access-token")]
    pub username: String,
    #[schema(value_type = String, format = Password)]
    pub token: Password,
}

impl From<GitCredentialStatus> for GitCredentialDto {
    fn from(status: GitCredentialStatus) -> Self {
        Self {
            configured: status.username.is_some(),
            username: status.username,
        }
    }
}

impl From<GitCredentialRequest> for GitCredentialInput {
    fn from(request: GitCredentialRequest) -> Self {
        Self {
            username: request.username,
            token: request.token.into_inner(),
        }
    }
}
