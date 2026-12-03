use ferrodock_domain::servers::{
    ServerInput, ServerNeed, ServerRecord, ServerReport, ServerStatus, SshKeyInput, SshKeyRecord,
    fingerprint_of,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::Password;

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ServerStatusDto {
    New,
    Preparing,
    Ready,
    Failed,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ServerNeedDto {
    Administrator,
    Docker,
    DockerAccess,
    Network,
    Folders,
    Proxy,
    WebPorts,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ServerReportDto {
    pub os: String,
    pub arch: String,
    pub cpus: u32,
    pub memory_mb: u64,
    pub disk_total_mb: u64,
    pub disk_free_mb: u64,
    pub docker_version: Option<String>,
    pub missing: Vec<ServerNeedDto>,
    pub setup_output: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ServerDto {
    pub id: Uuid,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub ssh_key_id: Uuid,
    pub host_key_fingerprint: Option<String>,
    pub address: Option<String>,
    pub status: ServerStatusDto,
    pub error_code: Option<String>,
    pub report: Option<ServerReportDto>,
    pub proxy_enabled: bool,
    pub terminal_enabled: bool,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub checked_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ServerRequest {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub ssh_key_id: Uuid,
    pub proxy_enabled: bool,
    pub terminal_enabled: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ServerSetupRequest {
    pub acme_email: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct DeleteServerQuery {
    pub abandon: Option<bool>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ServerQuery {
    pub server_id: Option<Uuid>,
}

#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PanelTerminalDto {
    pub enabled: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SshKeyDto {
    pub id: Uuid,
    pub name: String,
    pub public_key: String,
    pub fingerprint: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    pub last_used_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SshKeyRequest {
    pub name: String,
    #[schema(value_type = Option<String>)]
    pub private_key: Option<Password>,
    #[schema(value_type = Option<String>)]
    pub passphrase: Option<Password>,
}

impl From<ServerStatus> for ServerStatusDto {
    fn from(status: ServerStatus) -> Self {
        match status {
            ServerStatus::New => Self::New,
            ServerStatus::Preparing => Self::Preparing,
            ServerStatus::Ready => Self::Ready,
            ServerStatus::Failed => Self::Failed,
        }
    }
}

impl From<ServerNeed> for ServerNeedDto {
    fn from(need: ServerNeed) -> Self {
        match need {
            ServerNeed::Administrator => Self::Administrator,
            ServerNeed::Docker => Self::Docker,
            ServerNeed::DockerAccess => Self::DockerAccess,
            ServerNeed::Network => Self::Network,
            ServerNeed::Folders => Self::Folders,
            ServerNeed::Proxy => Self::Proxy,
            ServerNeed::WebPorts => Self::WebPorts,
        }
    }
}

impl From<ServerReport> for ServerReportDto {
    fn from(report: ServerReport) -> Self {
        Self {
            os: report.os,
            arch: report.arch,
            cpus: report.cpus,
            memory_mb: report.memory_mb,
            disk_total_mb: report.disk_total_mb,
            disk_free_mb: report.disk_free_mb,
            docker_version: report.docker_version,
            missing: report.missing.into_iter().map(Into::into).collect(),
            setup_output: report.setup_output,
        }
    }
}

impl From<ServerRecord> for ServerDto {
    fn from(server: ServerRecord) -> Self {
        Self {
            id: server.id.as_uuid(),
            name: server.name,
            host: server.host,
            port: server.port,
            username: server.username,
            ssh_key_id: server.ssh_key_id.as_uuid(),
            host_key_fingerprint: server.host_key.as_deref().and_then(fingerprint_of),
            address: server.address,
            status: server.status.into(),
            error_code: server.error_code,
            report: server.report.map(Into::into),
            proxy_enabled: server.proxy_enabled,
            terminal_enabled: server.terminal_enabled,
            checked_at: server.checked_at,
            created_at: server.created_at,
        }
    }
}

impl From<ServerRequest> for ServerInput {
    fn from(request: ServerRequest) -> Self {
        Self {
            name: request.name,
            host: request.host,
            port: request.port,
            username: request.username,
            ssh_key_id: request.ssh_key_id.into(),
            proxy_enabled: request.proxy_enabled,
            terminal_enabled: request.terminal_enabled,
        }
    }
}

impl From<SshKeyRecord> for SshKeyDto {
    fn from(key: SshKeyRecord) -> Self {
        Self {
            id: key.id.as_uuid(),
            fingerprint: fingerprint_of(&key.public_key),
            name: key.name,
            public_key: key.public_key,
            last_used_at: key.last_used_at,
            created_at: key.created_at,
        }
    }
}

impl From<SshKeyRequest> for SshKeyInput {
    fn from(request: SshKeyRequest) -> Self {
        Self {
            name: request.name,
            private_key: request.private_key.map(Password::into_inner),
            passphrase: request.passphrase.map(Password::into_inner),
        }
    }
}
