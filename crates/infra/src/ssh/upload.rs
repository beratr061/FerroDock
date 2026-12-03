use std::path::{Path, PathBuf};

use ferrodock_core::{AppError, AppResult};
use tokio_util::io::SyncIoBridge;

use super::{SshHost, quote};

const PIPE_SIZE: usize = 256 * 1024;

fn pack(directory: &Path, output: impl std::io::Write) -> std::io::Result<()> {
    let mut builder = tar::Builder::new(output);
    builder.follow_symlinks(false);
    builder.append_dir_all(".", directory)?;
    builder.into_inner()?.flush()
}

impl SshHost {
    pub async fn write_file(&self, path: &str, content: &[u8]) -> AppResult<()> {
        let target = quote(path);
        let staging = quote(&format!("{path}.tmp"));
        let command = format!("cat > {staging} && mv -f {staging} {target}");
        self.run_with(&command, content, &mut |_| {})
            .await?
            .ok("SERVER_WRITE_FAILED")
            .map(|_| ())
    }

    pub async fn remove_path(&self, path: &str) -> AppResult<()> {
        self.run(&format!("rm -rf -- {}", quote(path)))
            .await?
            .ok("SERVER_WRITE_FAILED")
            .map(|_| ())
    }

    pub async fn mirror_directory(&self, directory: &Path) -> AppResult<()> {
        let target = quote(&directory.to_string_lossy());
        let command = format!("mkdir -p {target} && tar -xf - -C {target}");
        let (reader, writer) = tokio::io::duplex(PIPE_SIZE);
        let source: PathBuf = directory.to_owned();
        let packing = tokio::task::spawn_blocking(move || pack(&source, SyncIoBridge::new(writer)));
        let output = self.run_with(&command, reader, &mut |_| {}).await?;
        packing
            .await
            .map_err(AppError::internal)?
            .map_err(AppError::internal)?;
        output.ok("SERVER_WRITE_FAILED").map(|_| ())
    }
}
