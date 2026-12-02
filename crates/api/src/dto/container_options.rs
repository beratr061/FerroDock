use ferrodock_domain::runtime_config::ContainerOptions;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct ContainerOptionsDto {
    pub run_init: bool,
    pub gpus: bool,
    pub shm_size_mb: Option<u32>,
    pub nofile_limit: Option<u32>,
    pub extra_hosts: Vec<String>,
    pub cap_add: Vec<String>,
    pub cap_drop: Vec<String>,
}

impl Default for ContainerOptionsDto {
    fn default() -> Self {
        ContainerOptions::default().into()
    }
}

impl From<ContainerOptions> for ContainerOptionsDto {
    fn from(options: ContainerOptions) -> Self {
        Self {
            run_init: options.run_init,
            gpus: options.gpus,
            shm_size_mb: options.shm_size_mb,
            nofile_limit: options.nofile_limit,
            extra_hosts: options.extra_hosts,
            cap_add: options.cap_add,
            cap_drop: options.cap_drop,
        }
    }
}

impl From<ContainerOptionsDto> for ContainerOptions {
    fn from(options: ContainerOptionsDto) -> Self {
        Self {
            run_init: options.run_init,
            gpus: options.gpus,
            shm_size_mb: options.shm_size_mb,
            nofile_limit: options.nofile_limit,
            extra_hosts: options.extra_hosts,
            cap_add: options.cap_add,
            cap_drop: options.cap_drop,
        }
    }
}
