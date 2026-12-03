use std::path::{Path, PathBuf};

use ferrodock_core::{AppError, AppResult};

use super::routers::render;
use crate::ssh::SshHost;

pub const REMOTE_PROXY_DIR: &str = "/etc/ferrodock/traefik/dynamic";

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
pub enum ProxyRoutes {
    Disabled,
    Local(PathBuf),
    Remote(SshHost),
}

async fn write_local(dir: &Path, name: &str, body: Vec<u8>) -> AppResult<()> {
    let staging = dir.join(format!(".{name}.tmp"));
    tokio::fs::write(&staging, body)
        .await
        .map_err(AppError::internal)?;
    tokio::fs::rename(&staging, dir.join(name))
        .await
        .map_err(AppError::internal)
}

async fn remove_local(path: &Path) -> AppResult<()> {
    match tokio::fs::remove_file(path).await {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(AppError::internal(error))
        }
        _ => Ok(()),
    }
}

impl ProxyRoutes {
    pub fn new(dir: Option<PathBuf>) -> Self {
        dir.map_or(Self::Disabled, Self::Local)
    }

    pub fn enabled(&self) -> bool {
        !matches!(self, Self::Disabled)
    }

    pub async fn publish(&self, app: &str, routes: &[Route], request_log: bool) -> AppResult<()> {
        let name = format!("app-{app}.yml");
        let remote_path = format!("{REMOTE_PROXY_DIR}/{name}");
        if routes.is_empty() {
            return match self {
                Self::Disabled => Ok(()),
                Self::Local(dir) => remove_local(&dir.join(name)).await,
                Self::Remote(host) => host.remove_path(&remote_path).await,
            };
        }
        let body = serde_json::to_vec_pretty(&render(app, routes, request_log))
            .map_err(AppError::internal)?;
        match self {
            Self::Disabled => Ok(()),
            Self::Local(dir) => write_local(dir, &name, body).await,
            Self::Remote(host) => host.write_file(&remote_path, &body).await,
        }
    }
}
