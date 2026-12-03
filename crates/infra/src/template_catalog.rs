use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ferrodock_core::{AppError, AppResult};
use reqwest::Client;
use serde::Deserialize;
use tokio::sync::Mutex;

const TIMEOUT: Duration = Duration::from_secs(30);
const MAX_AGE: Duration = Duration::from_hours(24);
const MAX_BYTES: usize = 16 * 1024 * 1024;
const CACHE_FILE: &str = "templates.json";

#[derive(Debug, Clone, Deserialize)]
pub struct Template {
    #[serde(default)]
    pub documentation: Option<String>,
    #[serde(default)]
    pub slogan: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub port: Option<String>,
    compose: String,
}

pub type Templates = BTreeMap<String, Template>;

impl Template {
    pub fn compose(&self) -> AppResult<String> {
        let bytes = STANDARD.decode(&self.compose).map_err(invalid)?;
        String::from_utf8(bytes).map_err(invalid)
    }

    pub fn main_port(&self) -> Option<u16> {
        self.port.as_deref()?.split(',').next()?.trim().parse().ok()
    }
}

#[derive(Debug, Clone)]
pub struct TemplateCatalog {
    http: Client,
    url: String,
    cache: PathBuf,
    refreshing: Arc<Mutex<()>>,
}

fn invalid(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> AppError {
    AppError::validation("TEMPLATE_CATALOG_INVALID").with_source(error)
}

fn unreachable(error: reqwest::Error) -> AppError {
    AppError::validation("TEMPLATE_CATALOG_UNREACHABLE").with_source(error)
}

fn parse(bytes: &[u8]) -> AppResult<Templates> {
    serde_json::from_slice(bytes).map_err(invalid)
}

impl TemplateCatalog {
    pub fn new(url: &str, data_dir: &std::path::Path, user_agent: &str) -> AppResult<Self> {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = Client::builder()
            .timeout(TIMEOUT)
            .user_agent(user_agent)
            .build()
            .map_err(AppError::internal)?;
        Ok(Self {
            http,
            url: url.to_owned(),
            cache: data_dir.join(CACHE_FILE),
            refreshing: Arc::default(),
        })
    }

    async fn is_fresh(&self) -> bool {
        let modified = tokio::fs::metadata(&self.cache)
            .await
            .and_then(|metadata| metadata.modified());
        modified.is_ok_and(|at| at.elapsed().is_ok_and(|age| age < MAX_AGE))
    }

    async fn download(&self) -> AppResult<Vec<u8>> {
        let mut response = self
            .http
            .get(&self.url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(unreachable)?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(unreachable)? {
            if body.len() + chunk.len() > MAX_BYTES {
                return Err(AppError::validation("TEMPLATE_CATALOG_INVALID"));
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }

    async fn refresh(&self) -> AppResult<Templates> {
        let body = self.download().await?;
        let templates = parse(&body)?;
        let staging = self.cache.with_extension("tmp");
        tokio::fs::write(&staging, body)
            .await
            .map_err(AppError::internal)?;
        tokio::fs::rename(&staging, &self.cache)
            .await
            .map_err(AppError::internal)?;
        Ok(templates)
    }

    async fn stored(&self) -> AppResult<Templates> {
        let body = tokio::fs::read(&self.cache)
            .await
            .map_err(AppError::internal)?;
        parse(&body)
    }

    pub async fn templates(&self) -> AppResult<Templates> {
        let _guard = self.refreshing.lock().await;
        if self.is_fresh().await
            && let Ok(templates) = self.stored().await
        {
            return Ok(templates);
        }
        match self.refresh().await {
            Ok(templates) => Ok(templates),
            Err(error) => {
                tracing::warn!(code = error.code(), "template catalogue not refreshed");
                self.stored().await.map_err(|_| error)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use ferrodock_core::Id;

    use super::*;

    const CATALOG: &str = r#"{"blog":{"slogan":"A blog","tags":["cms"],"port":"80, 81","compose":"c2VydmljZXM6IHt9","logo":"x.svg"}}"#;

    #[tokio::test]
    async fn the_stored_copy_is_used_when_the_source_is_down() -> AppResult<()> {
        let directory = std::env::temp_dir().join(format!("fd-templates-{}", Id::new()));
        std::fs::create_dir_all(&directory).map_err(AppError::internal)?;
        let catalog = TemplateCatalog::new("http://127.0.0.1:9/catalog", &directory, "test")?;
        let missing = catalog.templates().await.err().map(|error| error.code());
        assert_eq!(missing, Some("TEMPLATE_CATALOG_UNREACHABLE"));
        std::fs::write(directory.join(CACHE_FILE), CATALOG).map_err(AppError::internal)?;
        let templates = catalog.templates().await?;
        assert_eq!(templates["blog"].main_port(), Some(80));
        assert_eq!(templates["blog"].compose()?, "services: {}");
        Ok(())
    }
}
