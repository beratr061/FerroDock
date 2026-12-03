mod nixpacks;
mod planner;
mod railpack;
mod static_site;

use std::path::{Path, PathBuf};

use ferrodock_core::crypto::hex;
use ferrodock_core::{AppError, AppResult};
use sha2::{Digest, Sha256};

use crate::docker::DockerEngine;

pub use nixpacks::nixpacks;
pub use railpack::railpack;
pub use static_site::static_site;

pub type Pairs = Vec<(String, String)>;

#[derive(Clone, Copy)]
pub struct Workspace<'a> {
    pub docker: &'a DockerEngine,
    pub context: &'a Path,
    pub scratch: &'a Path,
    pub cache_key: &'a str,
    pub arguments: &'a [(String, String)],
    pub secrets: &'a [(String, String)],
    pub fresh: bool,
}

pub struct Recipe {
    pub dockerfile: PathBuf,
    pub arguments: Pairs,
    pub secrets: Pairs,
    pub drops_labels: bool,
}

impl std::fmt::Debug for Workspace<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Workspace")
            .field("context", &self.context)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Recipe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recipe")
            .field("dockerfile", &self.dockerfile)
            .finish_non_exhaustive()
    }
}

pub fn digest_pairs<'a>(pairs: impl IntoIterator<Item = &'a (String, String)>) -> String {
    let mut digest = Sha256::new();
    for part in pairs.into_iter().flat_map(|(key, value)| [key, value]) {
        digest.update(part.len().to_be_bytes());
        digest.update(part.as_bytes());
    }
    hex(&digest.finalize())
}

async fn write_recipe(scratch: &Path, name: &str, content: &str) -> AppResult<PathBuf> {
    let path = scratch.join(name);
    tokio::fs::write(&path, content)
        .await
        .map_err(AppError::internal)?;
    Ok(path)
}
