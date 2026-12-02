mod rules;
mod service;

use super::model::BuildKind;

pub use service::DetectionInput;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildSuggestion {
    pub build_kind: BuildKind,
    pub build_path: String,
    pub technology: Option<&'static str>,
    pub port: Option<u16>,
}
