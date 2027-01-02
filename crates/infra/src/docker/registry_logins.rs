use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ferrodock_core::{AppResult, Id};
use serde_json::{Map, Value, json};
use tokio_util::sync::CancellationToken;
use zeroize::Zeroizing;

use super::DockerEngine;
use super::image::is_registry;
use super::workload_options::WorkloadFile;
use crate::deploy_log::DeployLog;
use crate::process::run_logged;

pub const DOCKER_HUB: &str = "docker.io";
const DOCKER_HUB_CONFIG_KEY: &str = "https://index.docker.io/v1/";
const DOCKER_HUB_ALIASES: [&str; 5] = [
    DOCKER_HUB,
    "index.docker.io",
    "registry-1.docker.io",
    "registry.hub.docker.com",
    "hub.docker.com",
];

#[derive(Clone)]
pub struct RegistryLogin {
    pub host: String,
    pub username: String,
    pub password: Zeroizing<String>,
}

impl std::fmt::Debug for RegistryLogin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegistryLogin")
            .field("host", &self.host)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Default)]
pub struct RegistryLogins(Arc<[RegistryLogin]>);

pub(super) struct SignInFile {
    pub directory: String,
    pub file: WorkloadFile,
}

pub fn registry_host(address: &str) -> Option<String> {
    let address = address.trim().to_ascii_lowercase();
    let bare = address
        .split_once("://")
        .map_or(address.as_str(), |(_, rest)| rest);
    let host = bare.split('/').next().unwrap_or_default();
    if DOCKER_HUB_ALIASES.contains(&host) {
        Some(DOCKER_HUB.to_owned())
    } else {
        is_registry(host).then(|| host.to_owned())
    }
}

fn registry_of(image: &str) -> String {
    image
        .split_once('/')
        .filter(|(first, _)| is_registry(first))
        .and_then(|(first, _)| registry_host(first))
        .unwrap_or_else(|| DOCKER_HUB.to_owned())
}

impl RegistryLogins {
    pub fn new(logins: Vec<RegistryLogin>) -> Self {
        Self(logins.into())
    }

    fn cover(&self, image: &str) -> bool {
        let registry = registry_of(image);
        self.0.iter().any(|login| login.host == registry)
    }

    pub(super) fn config(&self) -> Option<Zeroizing<String>> {
        if self.0.is_empty() {
            return None;
        }
        let entries: Map<String, Value> = self
            .0
            .iter()
            .map(|login| {
                let pair = format!("{}:{}", login.username, login.password.as_str());
                let key = if login.host == DOCKER_HUB {
                    DOCKER_HUB_CONFIG_KEY
                } else {
                    &login.host
                };
                (key.to_owned(), json!({ "auth": STANDARD.encode(pair) }))
            })
            .collect();
        Some(Zeroizing::new(json!({ "auths": entries }).to_string()))
    }

    pub(super) fn sign_in_file(&self) -> Option<SignInFile> {
        let config = self.config()?;
        let directory = format!("/run/{}", Id::new());
        Some(SignInFile {
            file: WorkloadFile {
                path: format!("{directory}/config.json"),
                content: config.as_bytes().to_vec(),
            },
            directory,
        })
    }
}

impl DockerEngine {
    #[must_use]
    pub fn with_logins(self, logins: RegistryLogins) -> Self {
        Self { logins, ..self }
    }

    pub(super) fn signs_in_for(&self, image: &str) -> bool {
        self.logins.cover(image)
    }

    pub(super) async fn pull_signed_in(
        &self,
        image: &str,
        log: &DeployLog,
        cancel: &CancellationToken,
    ) -> AppResult<()> {
        let mut command = self.cli();
        command.args(["pull", image]);
        run_logged(command, log, cancel, "IMAGE_PULL_FAILED").await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn logins(host: &str) -> RegistryLogins {
        RegistryLogins::new(vec![RegistryLogin {
            host: host.to_owned(),
            username: "team".to_owned(),
            password: Zeroizing::new("p:?~>".to_owned()),
        }])
    }

    #[test]
    fn addresses_are_reduced_to_the_registry_host() {
        for (address, host) in [
            (" https://GHCR.io/acme ", "ghcr.io"),
            ("registry.example.com:5000", "registry.example.com:5000"),
            ("https://index.docker.io/v1/", DOCKER_HUB),
            ("hub.docker.com", DOCKER_HUB),
        ] {
            assert_eq!(registry_host(address).as_deref(), Some(host), "{address}");
        }
        for address in [
            "",
            "registry",
            "user@ghcr.io",
            "ghcr.io:x",
            "-a.io",
            "a b.io",
        ] {
            assert_eq!(registry_host(address), None, "{address}");
        }
    }

    #[test]
    fn a_login_is_used_only_for_images_of_its_registry() {
        let ghcr = logins("ghcr.io");
        assert!(ghcr.cover("ghcr.io/acme/api:1"));
        assert!(!ghcr.cover("nginx") && !ghcr.cover("ghcr.io.evil.example/acme/api"));
        let hub = logins(DOCKER_HUB);
        assert!(hub.cover("nginx") && hub.cover("acme/api") && hub.cover("docker.io/acme/api"));
        assert!(!hub.cover("ghcr.io/acme/api"));
        assert!(!RegistryLogins::default().cover("nginx"));
    }

    #[test]
    fn docker_reads_the_login_under_the_key_it_expects() -> AppResult<()> {
        assert!(RegistryLogins::default().config().is_none());
        for (host, key) in [("ghcr.io", "ghcr.io"), (DOCKER_HUB, DOCKER_HUB_CONFIG_KEY)] {
            let config = logins(host).config().unwrap_or_default();
            let config: Value =
                serde_json::from_str(&config).map_err(ferrodock_core::AppError::internal)?;
            let auth = config["auths"][key]["auth"].as_str().unwrap_or_default();
            assert_eq!(
                STANDARD.decode(auth).ok().as_deref(),
                Some(&b"team:p:?~>"[..])
            );
        }
        Ok(())
    }

    #[test]
    fn passwords_stay_out_of_debug_output() {
        assert!(!format!("{:?}", logins("ghcr.io")).contains("p:?"));
    }
}
