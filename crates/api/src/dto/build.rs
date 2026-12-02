use ferrodock_domain::applications::{BuildKind, BuildOptions};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BuildKindDto {
    Dockerfile,
    Compose,
    Railpack,
    Nixpacks,
    Static,
}

#[derive(Debug, Default, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct BuildOptionsDto {
    pub target: Option<String>,
    pub submodules: bool,
    pub spa: bool,
    pub isolated: bool,
}

impl From<BuildKind> for BuildKindDto {
    fn from(kind: BuildKind) -> Self {
        match kind {
            BuildKind::Dockerfile => Self::Dockerfile,
            BuildKind::Compose => Self::Compose,
            BuildKind::Railpack => Self::Railpack,
            BuildKind::Nixpacks => Self::Nixpacks,
            BuildKind::Static => Self::Static,
        }
    }
}

impl From<BuildKindDto> for BuildKind {
    fn from(kind: BuildKindDto) -> Self {
        match kind {
            BuildKindDto::Dockerfile => Self::Dockerfile,
            BuildKindDto::Compose => Self::Compose,
            BuildKindDto::Railpack => Self::Railpack,
            BuildKindDto::Nixpacks => Self::Nixpacks,
            BuildKindDto::Static => Self::Static,
        }
    }
}

impl From<BuildOptions> for BuildOptionsDto {
    fn from(options: BuildOptions) -> Self {
        Self {
            target: options.target,
            submodules: options.submodules,
            spa: options.spa,
            isolated: options.isolated,
        }
    }
}

impl From<BuildOptionsDto> for BuildOptions {
    fn from(options: BuildOptionsDto) -> Self {
        Self {
            target: options.target,
            submodules: options.submodules,
            spa: options.spa,
            isolated: options.isolated,
        }
    }
}
