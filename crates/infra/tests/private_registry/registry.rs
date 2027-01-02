use std::process::Command;
use std::time::Duration;

use ferrodock_core::{AppError, AppResult};
use ferrodock_infra::docker::RegistryLogin;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use zeroize::Zeroizing;

const IMAGE: &str = "registry:3";
const SOURCE: &str = "busybox:1.37";
const USERNAME: &str = "team";
const PASSWORD: &str = "aa?b~c>d?e~f";
const ACCOUNTS: &str = "team:$2y$05$VdcrTRCYzzQ4fNslr/4a1OtvTV7LbDjgTL7nJe.AyWJMB3FCUiEZO";
const START: &str =
    "printf '%s\\n' \"$ACCOUNTS\" > /accounts && exec registry serve /etc/distribution/config.yml";

pub struct PrivateRegistry {
    container: String,
    pub host: String,
}

fn docker(arguments: &[&str]) -> AppResult<String> {
    let output = Command::new("docker")
        .args(arguments)
        .output()
        .map_err(AppError::internal)?;
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "docker {arguments:?}: {errors}");
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn free_address() -> std::io::Result<String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    Ok(listener.local_addr()?.to_string())
}

async fn answers(host: &str) -> bool {
    let Ok(mut stream) = TcpStream::connect(host).await else {
        return false;
    };
    let asked = stream.write_all(b"GET /v2/ HTTP/1.0\r\n\r\n").await;
    asked.is_ok() && stream.read_u8().await.is_ok()
}

pub fn login(host: &str, password: &str) -> RegistryLogin {
    RegistryLogin {
        host: host.to_owned(),
        username: USERNAME.to_owned(),
        password: Zeroizing::new(password.to_owned()),
    }
}

impl PrivateRegistry {
    pub async fn start() -> AppResult<Self> {
        let host = free_address().map_err(AppError::internal)?;
        let publish = format!("--publish={host}:5000");
        let accounts = format!("ACCOUNTS={ACCOUNTS}");
        let container = docker(&[
            "run",
            "-d",
            &publish,
            "--env",
            &accounts,
            "--env=REGISTRY_AUTH=htpasswd",
            "--env=REGISTRY_AUTH_HTPASSWD_REALM=test",
            "--env=REGISTRY_AUTH_HTPASSWD_PATH=/accounts",
            "--entrypoint=sh",
            IMAGE,
            "-c",
            START,
        ])?;
        let registry = Self { container, host };
        for _ in 0..50 {
            if answers(&registry.host).await {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Ok(registry)
    }

    pub fn login(&self) -> RegistryLogin {
        login(&self.host, PASSWORD)
    }

    pub fn publish(&self, name: &str) -> AppResult<String> {
        let image = format!("{}/private/{name}:1", self.host);
        let scratch = tempfile::tempdir().map_err(AppError::internal)?;
        let config = scratch.path().to_string_lossy();
        let isolated = r#"{"credHelpers":{"ferrodock.invalid":"none"}}"#;
        std::fs::write(scratch.path().join("config.json"), isolated).map_err(AppError::internal)?;
        let password = format!("--password={PASSWORD}");
        let user = format!("--username={USERNAME}");
        docker(&["pull", "-q", SOURCE])?;
        docker(&["tag", SOURCE, &image])?;
        docker(&["--config", &config, "login", &user, &password, &self.host])?;
        docker(&["--config", &config, "push", "-q", &image])?;
        docker(&["rmi", "-f", &image])?;
        Ok(image)
    }
}

impl Drop for PrivateRegistry {
    fn drop(&mut self) {
        let removed = Command::new("docker")
            .args(["rm", "-f", "-v", &self.container])
            .output();
        drop(removed);
    }
}
