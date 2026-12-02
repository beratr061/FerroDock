use bollard::models::{DeviceRequest, HostConfig, ResourcesUlimits};
use bollard::query_parameters::UploadToContainerOptionsBuilder;
use ferrodock_core::{AppError, AppResult};

use super::{DockerEngine, docker_error};

const FILE_MODE: u32 = 0o644;

#[derive(Debug, Clone, Default)]
pub struct WorkloadOptions {
    pub run_init: bool,
    pub gpus: bool,
    pub shm_size_bytes: Option<i64>,
    pub nofile_limit: Option<i64>,
    pub extra_hosts: Vec<String>,
    pub cap_add: Vec<String>,
    pub cap_drop: Vec<String>,
}

#[derive(Clone)]
pub struct WorkloadFile {
    pub path: String,
    pub content: Vec<u8>,
}

impl std::fmt::Debug for WorkloadFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkloadFile")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

fn listed(items: &[String]) -> Option<Vec<String>> {
    (!items.is_empty()).then(|| items.to_vec())
}

fn every_gpu() -> DeviceRequest {
    DeviceRequest {
        count: Some(-1),
        capabilities: Some(vec![vec!["gpu".to_owned()]]),
        ..DeviceRequest::default()
    }
}

pub(super) fn with_options(host: HostConfig, options: &WorkloadOptions) -> HostConfig {
    let open_files = options.nofile_limit.map(|limit| ResourcesUlimits {
        name: Some("nofile".to_owned()),
        soft: Some(limit),
        hard: Some(limit),
    });
    HostConfig {
        init: Some(options.run_init),
        shm_size: options.shm_size_bytes,
        ulimits: open_files.map(|limit| vec![limit]),
        extra_hosts: listed(&options.extra_hosts),
        cap_add: listed(&options.cap_add),
        cap_drop: listed(&options.cap_drop),
        device_requests: options.gpus.then(|| vec![every_gpu()]),
        ..host
    }
}

fn archive(files: &[WorkloadFile]) -> std::io::Result<Vec<u8>> {
    let mut builder = tar::Builder::new(Vec::new());
    for file in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(file.content.len() as u64);
        header.set_mode(FILE_MODE);
        header.set_mtime(0);
        let path = file.path.trim_start_matches('/');
        builder.append_data(&mut header, path, file.content.as_slice())?;
    }
    builder.into_inner()
}

impl DockerEngine {
    pub(super) async fn write_files(&self, id: &str, files: &[WorkloadFile]) -> AppResult<()> {
        if files.is_empty() {
            return Ok(());
        }
        let body = archive(files).map_err(AppError::internal)?;
        let options = UploadToContainerOptionsBuilder::new().path("/").build();
        self.client
            .upload_to_container(id, Some(options), bollard::body_full(body.into()))
            .await
            .map_err(docker_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_files_under_the_container_root() -> std::io::Result<()> {
        let packed = archive(&[WorkloadFile {
            path: "/etc/app/config.yml".to_owned(),
            content: b"a: 1".to_vec(),
        }])?;
        let mut reader = tar::Archive::new(packed.as_slice());
        let entry = reader
            .entries()?
            .next()
            .ok_or(std::io::ErrorKind::NotFound)??;
        assert_eq!(entry.path()?.to_string_lossy(), "etc/app/config.yml");
        assert_eq!(entry.header().mode()?, FILE_MODE);
        Ok(())
    }

    #[test]
    fn leaves_docker_defaults_when_nothing_is_set() {
        let host = with_options(HostConfig::default(), &WorkloadOptions::default());
        assert!(host.cap_add.is_none() && host.ulimits.is_none() && host.device_requests.is_none());
    }
}
