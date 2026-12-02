use ferrodock_domain::variables::{Variable, VariableInput, VariableScope};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum VariableScopeDto {
    #[default]
    Runtime,
    Build,
    All,
}

impl From<VariableScope> for VariableScopeDto {
    fn from(scope: VariableScope) -> Self {
        match scope {
            VariableScope::Runtime => Self::Runtime,
            VariableScope::Build => Self::Build,
            VariableScope::All => Self::All,
        }
    }
}

impl From<VariableScopeDto> for VariableScope {
    fn from(scope: VariableScopeDto) -> Self {
        match scope {
            VariableScopeDto::Runtime => Self::Runtime,
            VariableScopeDto::Build => Self::Build,
            VariableScopeDto::All => Self::All,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct VariableDto {
    pub key: String,
    pub value: Option<String>,
    pub secret: bool,
    pub scope: VariableScopeDto,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct VariableInputDto {
    pub key: String,
    pub value: Option<String>,
    pub secret: bool,
    #[serde(default)]
    pub scope: VariableScopeDto,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReplaceVariablesRequest {
    pub variables: Vec<VariableInputDto>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RevealedVariableDto {
    pub value: String,
}

impl From<Variable> for VariableDto {
    fn from(variable: Variable) -> Self {
        Self {
            key: variable.key,
            value: variable.value,
            secret: variable.secret,
            scope: variable.scope.into(),
            updated_at: variable.updated_at,
        }
    }
}

impl From<VariableInputDto> for VariableInput {
    fn from(input: VariableInputDto) -> Self {
        Self {
            key: input.key,
            value: input.value,
            secret: input.secret,
            scope: input.scope.into(),
        }
    }
}
