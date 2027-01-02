use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use bollard::models::{ContainerCreateBody, HostConfig, Mount, MountType};
use ferrodock_core::{AppError, AppResult};
use serde_json::Value;

use super::DockerEngine;
use super::helper::helper_labels;
use super::host_access::HELPER_IMAGE;

const PLACE_SCRIPT: &str = include_str!("place_stack.sh");
const MANIFEST: &str = ".ferrodock.files";
const PLANTED_LINK_EXIT: i64 = 3;
const PLACE_FAILED: &str = "SERVER_WRITE_FAILED";

#[derive(Debug)]
pub(super) struct Placement<'a> {
    pub directory: &'a Path,
    pub mounted: &'a [String],
    pub kept: Option<&'a str>,
    pub trusted: bool,
}

pub fn staging_directory(directory: &Path) -> PathBuf {
    directory.with_extension("next")
}

pub(super) fn previous_directory(directory: &Path) -> PathBuf {
    directory.with_extension("previous")
}

fn bind_sources<'a>(service: &'a Value, staged: &'a Path) -> impl Iterator<Item = &'a Path> {
    service["volumes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|mount| mount["type"] == "bind")
        .filter_map(|mount| mount["source"].as_str())
        .filter_map(move |source| Path::new(source).strip_prefix(staged).ok())
}

fn uses_files(config: &Value, service: &Value, kind: &str) -> bool {
    service[kind].as_array().into_iter().flatten().any(|used| {
        let name = used["source"].as_str().unwrap_or_default();
        config[kind][name]["file"].is_string()
    })
}

pub(super) fn mounted_paths(config: &Value, staged: &Path) -> Vec<String> {
    let services = config["services"].as_object().into_iter().flatten();
    let paths: BTreeSet<String> = services
        .flat_map(|(_, service)| bind_sources(service, staged))
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .collect();
    paths.into_iter().collect()
}

pub(super) fn reads_placed_files(config: &Value, service: &Value, staged: &Path) -> bool {
    bind_sources(service, staged).any(|path| staged.join(path).exists())
        || ["configs", "secrets"]
            .iter()
            .any(|kind| uses_files(config, service, kind))
}

fn list(root: &Path, directory: &Path, found: &mut String) -> std::io::Result<()> {
    for entry in std::fs::read_dir(directory)? {
        let entry = entry?;
        if directory == root && entry.file_name() == ".git" {
            continue;
        }
        let path = entry.path();
        if let Ok(relative) = path.strip_prefix(root) {
            found.push_str(&relative.to_string_lossy().replace('\\', "/"));
            found.push('\n');
        }
        if entry.file_type()?.is_dir() {
            list(root, &path, found)?;
        }
    }
    Ok(())
}

pub(super) async fn write_manifest(staged: &Path) -> AppResult<()> {
    let root = staged.to_owned();
    tokio::task::spawn_blocking(move || {
        let mut found = String::new();
        list(&root, &root, &mut found)?;
        std::fs::write(root.join(MANIFEST), found)
    })
    .await
    .map_err(AppError::internal)?
    .map_err(AppError::internal)
}

fn body(placement: &Placement<'_>) -> ContainerCreateBody {
    let parent = placement.directory.parent().unwrap_or(placement.directory);
    let mount = Mount {
        target: Some("/stack".to_owned()),
        source: Some(parent.to_string_lossy().into_owned()),
        typ: Some(MountType::BIND),
        ..Mount::default()
    };
    let command = ["sh", "-c", PLACE_SCRIPT, "place"].map(str::to_owned);
    ContainerCreateBody {
        image: Some(HELPER_IMAGE.to_owned()),
        cmd: Some(
            command
                .into_iter()
                .chain(placement.mounted.iter().cloned())
                .collect(),
        ),
        env: Some(vec![
            format!("KEPT={}", placement.kept.unwrap_or_default()),
            format!("TRUSTED={}", placement.trusted),
        ]),
        user: Some("0".to_owned()),
        labels: Some(helper_labels()),
        host_config: Some(HostConfig {
            mounts: Some(vec![mount]),
            network_mode: Some("none".to_owned()),
            ..HostConfig::default()
        }),
        ..ContainerCreateBody::default()
    }
}

fn explain(error: AppError) -> AppError {
    let exit_code = error.params().get("exit_code").and_then(Value::as_i64);
    if exit_code == Some(PLANTED_LINK_EXIT) {
        AppError::validation("COMPOSE_OPTION_FORBIDDEN")
            .with_param("service", "compose")
            .with_param("option", "volumes")
    } else {
        error
    }
}

impl DockerEngine {
    pub(super) async fn place_stack(&self, placement: &Placement<'_>) -> AppResult<()> {
        self.ensure_image(HELPER_IMAGE).await?;
        self.run_helper(body(placement), PLACE_FAILED)
            .await
            .map_err(explain)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn config(staged: &Path) -> Value {
        let source = |path: &str| staged.join(path).to_string_lossy().into_owned();
        json!({
            "services": {
                "db": { "volumes": [{ "type": "bind", "source": source("data"), "target": "/d" }] },
                "web": {
                    "volumes": [
                        { "type": "bind", "source": source("html"), "target": "/html" },
                        { "type": "bind", "source": "/etc/hosts", "target": "/hosts" },
                        { "type": "volume", "source": "cache", "target": "/cache" }
                    ]
                },
                "api": { "secrets": [{ "source": "token" }] }
            },
            "secrets": { "token": { "file": source("token.txt") } }
        })
    }

    #[test]
    fn only_services_that_read_placed_files_are_refreshed() -> std::io::Result<()> {
        let staged = std::env::temp_dir().join(format!("fd-place-{}", ferrodock_core::Id::new()));
        std::fs::create_dir_all(staged.join("html"))?;
        let config = config(&staged);
        assert_eq!(mounted_paths(&config, &staged), ["data", "html"]);
        let refreshed =
            |name: &str| reads_placed_files(&config, &config["services"][name], &staged);
        assert!(refreshed("web") && refreshed("api") && !refreshed("db"));
        std::fs::remove_dir_all(staged)
    }
}
