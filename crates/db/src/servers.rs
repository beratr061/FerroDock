use async_trait::async_trait;
use ferrodock_core::{AppResult, Id};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

#[derive(Debug, Clone)]
pub struct SshKeyRecord {
    pub id: Id,
    pub organization_id: Id,
    pub name: String,
    pub public_key: String,
    pub private_enc: String,
    pub last_used_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerStatus {
    New,
    Preparing,
    Ready,
    Failed,
}

impl ServerStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Preparing => "preparing",
            Self::Ready => "ready",
            Self::Failed => "failed",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "ready" => Self::Ready,
            "new" => Self::New,
            "preparing" => Self::Preparing,
            _ => Self::Failed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerNeed {
    Administrator,
    Docker,
    DockerAccess,
    Network,
    Folders,
    Proxy,
    WebPorts,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerReport {
    pub os: String,
    pub arch: String,
    pub cpus: u32,
    pub memory_mb: u64,
    pub disk_total_mb: u64,
    pub disk_free_mb: u64,
    pub docker_version: Option<String>,
    pub missing: Vec<ServerNeed>,
    pub setup_output: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ServerRecord {
    pub id: Id,
    pub organization_id: Id,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub ssh_key_id: Id,
    pub host_key: Option<String>,
    pub address: Option<String>,
    pub status: ServerStatus,
    pub error_code: Option<String>,
    pub report: Option<ServerReport>,
    pub proxy_enabled: bool,
    pub terminal_enabled: bool,
    pub checked_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Clone)]
pub struct ServerCheck {
    pub status: ServerStatus,
    pub error_code: Option<String>,
    pub host_key: Option<String>,
    pub address: Option<String>,
    pub report: Option<ServerReport>,
}

#[async_trait]
pub trait ServerRepo: Send + Sync + 'static {
    async fn ssh_keys(&self, organization_id: Id) -> AppResult<Vec<SshKeyRecord>>;
    async fn ssh_key(&self, organization_id: Id, id: Id) -> AppResult<Option<SshKeyRecord>>;
    async fn add_ssh_key(&self, key: SshKeyRecord) -> AppResult<()>;
    async fn delete_ssh_key(&self, organization_id: Id, id: Id) -> AppResult<bool>;
    async fn servers(&self, organization_id: Id) -> AppResult<Vec<ServerRecord>>;
    async fn watched_servers(&self) -> AppResult<Vec<ServerRecord>>;
    async fn server(&self, id: Id) -> AppResult<Option<ServerRecord>>;
    async fn save_server(&self, server: ServerRecord) -> AppResult<()>;
    async fn record_check(&self, id: Id, check: ServerCheck) -> AppResult<()>;
    async fn begin_setup(&self, id: Id) -> AppResult<bool>;
    async fn fail_interrupted_setups(&self, error_code: &str) -> AppResult<()>;
    async fn workload_count(&self, server_id: Id) -> AppResult<i64>;
    async fn delete_server(&self, id: Id) -> AppResult<bool>;
    async fn panel_terminal(&self) -> AppResult<bool>;
    async fn set_panel_terminal(&self, enabled: bool) -> AppResult<()>;
}
