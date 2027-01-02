use ferrodock_domain::registries::{Registry, RegistryInput};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::Password;

#[derive(Debug, Serialize, ToSchema)]
pub struct RegistryDto {
    pub id: Uuid,
    #[schema(example = "ghcr.io")]
    pub host: String,
    pub username: String,
    pub server_id: Option<Uuid>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct RegistryRequest {
    #[schema(example = "ghcr.io")]
    pub host: String,
    pub username: String,
    #[schema(value_type = Option<String>, format = Password)]
    pub password: Option<Password>,
    pub server_id: Option<Uuid>,
}

impl From<Registry> for RegistryDto {
    fn from(registry: Registry) -> Self {
        Self {
            id: registry.id.as_uuid(),
            host: registry.host,
            username: registry.username,
            server_id: registry.server_id.map(|id| id.as_uuid()),
            created_at: registry.created_at,
        }
    }
}

impl From<RegistryRequest> for RegistryInput {
    fn from(request: RegistryRequest) -> Self {
        Self {
            host: request.host,
            username: request.username,
            password: request.password.map(Password::into_inner),
            server_id: request.server_id.map(Into::into),
        }
    }
}
