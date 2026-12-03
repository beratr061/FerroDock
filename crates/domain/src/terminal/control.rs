use ferrodock_core::AppResult;
use ferrodock_infra::docker::{DockerEngine, HostHelper, ShellSize};
use ferrodock_infra::ssh::RemoteShellControl;

#[derive(Debug)]
pub enum ShellControl {
    Container {
        docker: Box<DockerEngine>,
        exec_id: String,
        _host: Option<Box<HostHelper>>,
    },
    Remote(RemoteShellControl),
    #[cfg(test)]
    Detached,
}

impl ShellControl {
    pub async fn resize(&self, size: ShellSize) -> AppResult<()> {
        match self {
            Self::Container {
                docker, exec_id, ..
            } => docker.resize_shell(exec_id, size).await,
            Self::Remote(control) => control.resize(size).await,
            #[cfg(test)]
            Self::Detached => Ok(()),
        }
    }

    pub async fn exit_code(&self) -> Option<i64> {
        match self {
            Self::Container {
                docker, exec_id, ..
            } => docker.shell_exit_code(exec_id).await,
            Self::Remote(control) => control.exit_code(),
            #[cfg(test)]
            Self::Detached => None,
        }
    }

    pub async fn close(&self) {
        if let Self::Remote(control) = self {
            control.close().await;
        }
    }
}
