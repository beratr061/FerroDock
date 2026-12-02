use std::collections::HashMap;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::{AppError, AppResult};
use ferrodock_db::variables::{NewVariable, VariableRecord};
use time::OffsetDateTime;

use super::references::{Plain, Values};
use super::validate::{validate_keys, validate_value};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VariableScope {
    #[default]
    Runtime,
    Build,
    All,
}

impl VariableScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Runtime => "runtime",
            Self::Build => "build",
            Self::All => "all",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "build" => Self::Build,
            "all" => Self::All,
            _ => Self::Runtime,
        }
    }
}

#[derive(Debug, Clone)]
pub struct VariableInput {
    pub key: String,
    pub value: Option<String>,
    pub secret: bool,
    pub scope: VariableScope,
}

#[derive(Debug, Clone)]
pub struct Variable {
    pub key: String,
    pub value: Option<String>,
    pub secret: bool,
    pub scope: VariableScope,
    pub updated_at: OffsetDateTime,
}

#[derive(Clone)]
pub struct VariableVault(SecretBox);

impl VariableVault {
    pub fn new(secrets: SecretBox) -> Self {
        Self(secrets)
    }

    pub fn open(&self, sealed: &str) -> AppResult<String> {
        let bytes = self.0.decrypt(sealed)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| AppError::validation("SECRET_CORRUPTED"))
    }

    pub fn open_all(&self, records: &[VariableRecord]) -> AppResult<Values> {
        records
            .iter()
            .map(|record| {
                let plain = Plain {
                    value: self.open(&record.value_enc)?,
                    secret: record.secret,
                };
                Ok((record.key.clone(), plain))
            })
            .collect()
    }

    pub fn present_all(&self, records: Vec<VariableRecord>) -> AppResult<Vec<Variable>> {
        records
            .into_iter()
            .map(|record| {
                let shown = (!record.secret).then(|| self.open(&record.value_enc));
                Ok(Variable {
                    value: shown.transpose()?,
                    key: record.key,
                    secret: record.secret,
                    scope: VariableScope::parse(&record.scope),
                    updated_at: record.updated_at,
                })
            })
            .collect()
    }

    pub fn seal_all(
        &self,
        inputs: &[VariableInput],
        current: Vec<VariableRecord>,
    ) -> AppResult<Vec<NewVariable>> {
        validate_keys(inputs.iter().map(|input| input.key.as_str()))?;
        let current: HashMap<String, String> = current
            .into_iter()
            .map(|record| (record.key, record.value_enc))
            .collect();
        inputs
            .iter()
            .map(|input| self.seal(input, current.get(&input.key)))
            .collect()
    }

    fn seal(&self, input: &VariableInput, existing: Option<&String>) -> AppResult<NewVariable> {
        let value_enc = match (&input.value, existing) {
            (Some(value), _) => {
                validate_value(&input.key, value)?;
                self.0.encrypt(value.as_bytes())?
            }
            (None, Some(sealed)) => sealed.clone(),
            (None, None) => {
                return Err(AppError::validation("VARIABLE_VALUE_REQUIRED")
                    .with_param("key", input.key.as_str()));
            }
        };
        Ok(NewVariable {
            key: input.key.clone(),
            value_enc,
            secret: input.secret,
            scope: input.scope.as_str().to_owned(),
        })
    }
}
