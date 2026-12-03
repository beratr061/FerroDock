use ferrodock_domain::applications::{BuildSuggestion, DetectionInput};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::build::BuildKindDto;

#[derive(Debug, Deserialize, ToSchema)]
pub struct DetectBuildRequest {
    pub url: String,
    pub branch: Option<String>,
    pub directory: Option<String>,
    pub application_id: Option<Uuid>,
    pub connection_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct BuildSuggestionDto {
    pub build_kind: BuildKindDto,
    pub build_path: String,
    pub technology: Option<String>,
    pub port: Option<u16>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ComposePreviewDto {
    pub document: String,
}

fn text_or(value: Option<String>, fallback: &str) -> String {
    value
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| fallback.to_owned())
}

impl From<DetectBuildRequest> for DetectionInput {
    fn from(request: DetectBuildRequest) -> Self {
        Self {
            url: request.url.trim().to_owned(),
            branch: text_or(request.branch, "main"),
            directory: text_or(request.directory, "."),
            application_id: request.application_id.map(Into::into),
            connection_id: request.connection_id.map(Into::into),
        }
    }
}

impl From<BuildSuggestion> for BuildSuggestionDto {
    fn from(suggestion: BuildSuggestion) -> Self {
        Self {
            build_kind: suggestion.build_kind.into(),
            build_path: suggestion.build_path,
            technology: suggestion.technology.map(str::to_owned),
            port: suggestion.port,
        }
    }
}
