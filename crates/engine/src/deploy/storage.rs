use std::time::Duration;

use ferrodock_core::AppResult;
use ferrodock_db::runtime_config::{HealthCheckRecord, MountRecord, WorkloadRecord};
use ferrodock_infra::docker::{
    APPLICATION_LABEL, HealthProbe, MountSource, WorkloadFile, WorkloadHealth, WorkloadMount,
    WorkloadOptions, WorkloadPort,
};

use super::artifact::Job;

#[derive(Debug, Clone, Default)]
pub struct Storage {
    pub mounts: Vec<WorkloadMount>,
    pub ports: Vec<WorkloadPort>,
    pub workload: WorkloadRecord,
    pub files: Vec<WorkloadFile>,
}

fn seconds(value: u16) -> Duration {
    Duration::from_secs(u64::from(value))
}

fn health(check: &HealthCheckRecord) -> WorkloadHealth {
    let probe = match check.port {
        Some(port) if check.kind == "http" => HealthProbe::Http {
            port,
            path: check.target.clone(),
        },
        _ => HealthProbe::Command(check.target.clone()),
    };
    WorkloadHealth {
        probe,
        interval: seconds(check.interval_seconds),
        timeout: seconds(check.timeout_seconds),
        retries: check.retries,
        start_period: seconds(check.start_period_seconds),
    }
}

impl Storage {
    pub fn health(&self) -> Option<WorkloadHealth> {
        self.workload.health.as_ref().map(health)
    }

    fn exclusive_resource(&self) -> Option<&'static str> {
        if !self.ports.is_empty() {
            return Some("Published host ports");
        }
        let writable = self.mounts.iter().any(|mount| !mount.read_only);
        writable.then_some("Writable mounts")
    }

    pub fn options(&self) -> WorkloadOptions {
        let options = &self.workload.options;
        WorkloadOptions {
            run_init: options.run_init,
            gpus: options.gpus,
            shm_size_bytes: options.shm_size_mb.map(|mb| i64::from(mb) * 1024 * 1024),
            nofile_limit: options.nofile_limit.map(i64::from),
            extra_hosts: options.extra_hosts.clone(),
            cap_add: options.cap_add.clone(),
            cap_drop: options.cap_drop.clone(),
        }
    }
}

impl Job<'_> {
    pub async fn storage(&self) -> AppResult<Storage> {
        let configs = &self.ctx.runtime_configs;
        let settings_id = self.application.settings_id();
        let mut config = configs.runtime_config(settings_id).await?;
        if self.application.preview_of.is_some() {
            self.log
                .step("Preview: host ports, host folders and container files are left out")
                .await;
            config.ports.clear();
            config.mounts.retain(|mount| mount.kind == "volume");
        }
        let mut mounts = Vec::with_capacity(config.mounts.len());
        for record in config.mounts {
            mounts.push(self.prepare_mount(record).await?);
        }
        let ports = config
            .ports
            .into_iter()
            .map(|port| WorkloadPort {
                published: port.published,
                target: port.target,
                protocol: port.protocol,
            })
            .collect();
        let workload = configs.workload(settings_id).await?;
        Ok(Storage {
            mounts,
            ports,
            workload,
            files: self.files().await?,
        })
    }

    async fn files(&self) -> AppResult<Vec<WorkloadFile>> {
        if self.application.preview_of.is_some() {
            return Ok(Vec::new());
        }
        let records = self.ctx.runtime_configs.files(self.application.id).await?;
        records
            .into_iter()
            .map(|file| {
                Ok(WorkloadFile {
                    content: self.ctx.secrets.decrypt(&file.content_enc)?.to_vec(),
                    path: file.path,
                })
            })
            .collect()
    }

    async fn prepare_mount(&self, record: MountRecord) -> AppResult<WorkloadMount> {
        let (kind, source) = if record.kind == "volume" {
            let name = self.names.volume(&record.source);
            let application_id = self.application.id.to_string();
            self.ctx
                .docker
                .ensure_volume(&name, (APPLICATION_LABEL, &application_id))
                .await?;
            (MountSource::Volume, name)
        } else {
            (MountSource::Bind, record.source)
        };
        Ok(WorkloadMount {
            kind,
            source,
            target: record.target,
            read_only: record.read_only,
        })
    }

    pub async fn replaces_running(&self, storage: &Storage) -> bool {
        if self.application.strategy != "blue_green" {
            return true;
        }
        let Some(reason) = storage.exclusive_resource() else {
            return false;
        };
        self.log
            .step(&format!(
                "{reason} cannot be shared; replacing the running container"
            ))
            .await;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storage(read_only: bool) -> Storage {
        Storage {
            mounts: vec![WorkloadMount {
                kind: MountSource::Volume,
                source: "data".to_owned(),
                target: "/data".to_owned(),
                read_only,
            }],
            ..Storage::default()
        }
    }

    #[test]
    fn two_versions_never_write_to_the_same_mount() {
        assert_eq!(storage(false).exclusive_resource(), Some("Writable mounts"));
        assert_eq!(storage(true).exclusive_resource(), None);
    }
}
