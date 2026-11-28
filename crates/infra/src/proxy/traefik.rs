use std::path::PathBuf;

use ferrodock_core::{AppError, AppResult};

use super::routers::render;

#[derive(Debug, Clone)]
pub struct Route {
    pub key: String,
    pub host: String,
    pub path_prefix: String,
    pub port: u16,
    pub https: bool,
    pub lets_encrypt: bool,
    pub strip_prefix: bool,
    pub redirect_from: Option<String>,
    pub target: String,
    pub basic_auth: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ProxyRoutes {
    dir: Option<PathBuf>,
}

impl ProxyRoutes {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self { dir }
    }

    pub fn enabled(&self) -> bool {
        self.dir.is_some()
    }

    pub async fn publish(&self, app: &str, routes: &[Route]) -> AppResult<()> {
        let Some(dir) = &self.dir else { return Ok(()) };
        let target = dir.join(format!("app-{app}.yml"));
        if routes.is_empty() {
            return match tokio::fs::remove_file(&target).await {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    Err(AppError::internal(error))
                }
                _ => Ok(()),
            };
        }
        let body = serde_json::to_vec_pretty(&render(app, routes)).map_err(AppError::internal)?;
        let staging = dir.join(format!(".app-{app}.yml.tmp"));
        tokio::fs::write(&staging, body)
            .await
            .map_err(AppError::internal)?;
        tokio::fs::rename(&staging, &target)
            .await
            .map_err(AppError::internal)
    }
}
