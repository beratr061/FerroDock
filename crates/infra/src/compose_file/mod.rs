mod addresses;
mod host_access;
mod magic;
mod normalize;
mod references;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use ferrodock_core::{AppError, AppResult};
use serde_json::{Map, Value};

pub use self::addresses::{Address, PublishedAddress};
pub use self::normalize::{StackFile, StackLayout};
use self::references::{Reference, References, collect};

pub const MAX_COMPOSE_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone)]
pub struct ComposeFile {
    document: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    pub key: String,
    pub default: Option<String>,
    pub required: bool,
}

type Entry = (String, Option<String>);

fn invalid(detail: &dyn std::fmt::Display) -> AppError {
    AppError::validation("COMPOSE_CONFIG_INVALID").with_param("detail", detail.to_string())
}

fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

fn environment(service: &Value) -> Vec<Entry> {
    match service.get("environment") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(|item| match item.split_once('=') {
                Some((key, value)) => (key.to_owned(), Some(value.to_owned())),
                None => (item.to_owned(), None),
            })
            .collect(),
        Some(Value::Object(fields)) => fields
            .iter()
            .map(|(key, value)| (key.clone(), scalar(value)))
            .collect(),
        _ => Vec::new(),
    }
}

impl ComposeFile {
    pub fn parse(content: &str) -> AppResult<Self> {
        if content.len() > MAX_COMPOSE_BYTES {
            return Err(AppError::validation("COMPOSE_TOO_LARGE")
                .with_param("max_kb", MAX_COMPOSE_BYTES / 1024));
        }
        let document: Value = serde_saphyr::from_str(content).map_err(|error| invalid(&error))?;
        let Value::Object(document) = document else {
            return Err(invalid(&"the file has no services"));
        };
        let services = document.get("services").and_then(Value::as_object);
        let valid = services.is_some_and(|services| {
            !services.is_empty() && services.values().all(Value::is_object)
        });
        if valid {
            Ok(Self { document })
        } else {
            Err(invalid(&"the file has no services"))
        }
    }

    fn services(&self) -> impl Iterator<Item = (&String, &Value)> {
        self.document
            .get("services")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
    }

    pub fn service_names(&self) -> Vec<String> {
        self.services().map(|(name, _)| name.clone()).collect()
    }

    fn references(&self) -> References {
        let mut found = References::new();
        for (_, section) in &self.document {
            collect(&mut found, section);
        }
        let passed_on = self
            .services()
            .flat_map(|(_, service)| environment(service))
            .filter(|(_, value)| value.is_none());
        for (key, _) in passed_on {
            found.entry(key).or_default();
        }
        found
    }

    pub fn missing_secrets(&self, current: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        let references = self.references();
        magic::missing_secrets(references.keys().map(String::as_str), current)
    }

    pub fn settings(&self) -> Vec<Setting> {
        self.references()
            .into_iter()
            .filter(|(key, _)| !magic::is_generated(key) && magic::address_key(key).is_none())
            .map(|(key, Reference { default, required })| Setting {
                key,
                default,
                required,
            })
            .collect()
    }
}
