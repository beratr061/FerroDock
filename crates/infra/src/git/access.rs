use std::io::Write;
use std::path::{Path, PathBuf};

use ferrodock_core::{AppError, AppResult, Id};
use tokio::process::Command;

use super::source::parse_repository_url;
use crate::process::isolated;

#[derive(Debug, Clone, Copy)]
pub struct GitAccess<'a> {
    pub url: &'a str,
    pub private_key: Option<&'a [u8]>,
    pub https_login: Option<HttpsLogin<'a>>,
    pub known_hosts: &'a Path,
}

#[derive(Clone, Copy)]
pub struct HttpsLogin<'a> {
    pub username: &'a str,
    pub token: &'a str,
}

impl std::fmt::Debug for HttpsLogin<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpsLogin")
            .field("username", &self.username)
            .finish_non_exhaustive()
    }
}

const ENV_CREDENTIAL_HELPER: &str = "!f() { test \"$1\" = get && printf 'username=%s\\npassword=%s\\n' \"$FD_GIT_USERNAME\" \"$FD_GIT_PASSWORD\"; }; f";

fn with_https_login(command: &mut Command, url: &str, login: HttpsLogin<'_>) {
    let Some(host) = url
        .strip_prefix("https://")
        .and_then(|rest| rest.split('/').next())
    else {
        return;
    };
    let helper = format!("credential.https://{host}.helper={ENV_CREDENTIAL_HELPER}");
    command
        .env("FD_GIT_USERNAME", login.username)
        .env("FD_GIT_PASSWORD", login.token)
        .args(["-c", "credential.helper="])
        .args(["-c", &helper]);
}

#[derive(Debug)]
pub(super) struct KeyFile(PathBuf);

impl Drop for KeyFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn write_key(material: &[u8]) -> AppResult<KeyFile> {
    let path = std::env::temp_dir().join(format!("fd-key-{}", Id::new()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&path).map_err(AppError::internal)?;
    let guard = KeyFile(path);
    file.write_all(material).map_err(AppError::internal)?;
    Ok(guard)
}

fn quoted(path: &Path) -> AppResult<String> {
    let text = path.to_string_lossy().replace('\\', "/");
    if text.contains(['\'', '\n']) {
        return Err(AppError::validation("CHECKOUT_PATH_INVALID"));
    }
    Ok(format!("'{text}'"))
}

fn ssh_command(key: &Path, known_hosts: &Path) -> AppResult<String> {
    Ok(format!(
        "ssh -i {} -o IdentitiesOnly=yes -o BatchMode=yes -o StrictHostKeyChecking=accept-new -o UserKnownHostsFile={}",
        quoted(key)?,
        quoted(known_hosts)?
    ))
}

pub(super) fn git() -> Command {
    let mut command = isolated("git");
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_ALLOW_PROTOCOL", "https:ssh")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args([
            "-c",
            "core.symlinks=false",
            "-c",
            "protocol.file.allow=never",
        ]);
    command
}

#[derive(Debug)]
pub(super) struct Authorized<'a> {
    access: GitAccess<'a>,
    key: Option<KeyFile>,
}

impl<'a> Authorized<'a> {
    pub(super) async fn new(access: GitAccess<'a>) -> AppResult<Self> {
        parse_repository_url(access.url)?;
        let key = access.private_key.map(write_key).transpose()?;
        if let (Some(_), Some(parent)) = (&key, access.known_hosts.parent()) {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(AppError::internal)?;
        }
        Ok(Self { access, key })
    }

    pub(super) fn command(&self) -> AppResult<Command> {
        let mut command = git();
        if let Some(login) = self.access.https_login {
            with_https_login(&mut command, self.access.url, login);
        }
        if let Some(key) = &self.key {
            let ssh = ssh_command(&key.0, self.access.known_hosts)?;
            command.env("GIT_SSH_COMMAND", ssh);
        }
        Ok(command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_login_travels_in_the_environment_only() {
        let mut command = git();
        let login = HttpsLogin {
            username: "x-access-token",
            token: "ghp_secret",
        };
        with_https_login(&mut command, "https://github.com/acme/web.git", login);
        let std = command.as_std();
        let args: Vec<String> = std
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(args.iter().all(|arg| !arg.contains("ghp_secret")));
        assert!(
            args.iter()
                .any(|arg| arg.starts_with("credential.https://github.com.helper=!f()"))
        );
        let password = std
            .get_envs()
            .find(|(name, _)| *name == "FD_GIT_PASSWORD")
            .and_then(|(_, value)| value);
        assert_eq!(
            password
                .map(|v| v.to_string_lossy().into_owned())
                .as_deref(),
            Some("ghp_secret")
        );
        assert!(!format!("{login:?}").contains("ghp_secret"));
    }
}
