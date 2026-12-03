use std::path::{Path, PathBuf};
use std::sync::Weak;

use ferrodock_core::{AppError, AppResult};
use tokio::io::{AsyncRead, AsyncWrite, copy_bidirectional};
use tokio::task::JoinHandle;

use super::pool::{Slot, SshHost};
use crate::docker::DockerEngine;

const DOCKER_SOCKET: &str = "/var/run/docker.sock";

pub(super) struct Tunnel {
    docker: DockerEngine,
    path: PathBuf,
    listener: JoinHandle<()>,
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        self.listener.abort();
        let _ = std::fs::remove_file(&self.path);
    }
}

async fn carry(host: SshHost, mut client: impl AsyncRead + AsyncWrite + Unpin) {
    let opened = match host.session().await {
        Ok(session) => session.open_socket(DOCKER_SOCKET).await,
        Err(error) => Err(error),
    };
    match opened {
        Ok(channel) => {
            let mut remote = channel.into_stream();
            let _ = copy_bidirectional(&mut client, &mut remote).await;
        }
        Err(error) => tracing::debug!(code = error.code(), "docker tunnel not opened"),
    }
}

#[cfg(unix)]
fn listen(path: &Path, slot: Weak<Slot>) -> AppResult<JoinHandle<()>> {
    use std::os::unix::fs::DirBuilderExt;

    if let Some(directory) = path.parent() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(directory)
            .map_err(AppError::internal)?;
    }
    let listener = tokio::net::UnixListener::bind(path).map_err(AppError::internal)?;
    let accepting = async move {
        while let Ok((client, _)) = listener.accept().await {
            let Some(slot) = slot.upgrade() else { return };
            tokio::spawn(carry(SshHost { slot }, client));
        }
    };
    Ok(tokio::spawn(accepting))
}

#[cfg(windows)]
fn listen(path: &Path, slot: Weak<Slot>) -> AppResult<JoinHandle<()>> {
    use tokio::net::windows::named_pipe::ServerOptions;

    let mut server = ServerOptions::new()
        .first_pipe_instance(true)
        .create(path)
        .map_err(AppError::internal)?;
    let name = path.to_owned();
    let accepting = async move {
        while server.connect().await.is_ok() {
            let Ok(next) = ServerOptions::new().create(&name) else {
                return;
            };
            let client = std::mem::replace(&mut server, next);
            let Some(slot) = slot.upgrade() else { return };
            tokio::spawn(carry(SshHost { slot }, client));
        }
    };
    Ok(tokio::spawn(accepting))
}

impl SshHost {
    pub async fn docker(&self) -> AppResult<DockerEngine> {
        self.session().await?;
        let mut tunnel = self.slot.tunnel.lock().await;
        if let Some(open) = tunnel.as_ref() {
            return Ok(open.docker.clone());
        }
        let path = self.slot.socket.clone();
        let listener = listen(&path, std::sync::Arc::downgrade(&self.slot))?;
        let mut opened = Tunnel {
            docker: DockerEngine::at_socket(&path)?,
            listener,
            path,
        };
        opened.docker = opened.docker.negotiated().await?;
        let docker = opened.docker.clone();
        *tunnel = Some(opened);
        Ok(docker)
    }
}
