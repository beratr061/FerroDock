use ferrodock_core::Id;
use ferrodock_domain::organizing::{CopyTarget, Tag, TagDeployment};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct CloneRequest {
    pub environment_id: Uuid,
    pub name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MoveRequest {
    pub environment_id: Uuid,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TagsRequest {
    pub tags: Vec<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TagDto {
    pub name: String,
    pub applications: Vec<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TagDeploymentDto {
    pub started: usize,
    pub refused: usize,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ComposeContentDto {
    pub content: String,
}

impl From<CloneRequest> for CopyTarget {
    fn from(request: CloneRequest) -> Self {
        Self {
            environment_id: request.environment_id.into(),
            name: request.name,
        }
    }
}

impl From<Tag> for TagDto {
    fn from(tag: Tag) -> Self {
        Self {
            name: tag.name,
            applications: tag.applications.iter().map(Id::as_uuid).collect(),
        }
    }
}

impl From<TagDeployment> for TagDeploymentDto {
    fn from(outcome: TagDeployment) -> Self {
        Self {
            started: outcome.started,
            refused: outcome.refused,
        }
    }
}
