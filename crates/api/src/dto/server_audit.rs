use ferrodock_domain::servers::{Exposure, HardeningReport, OpenPort, Safety};
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SafetyDto {
    Good,
    Warning,
    Risk,
    Unknown,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExposureDto {
    Internal,
    Expected,
    Unusual,
    Dangerous,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OpenPortDto {
    pub protocol: String,
    pub port: u16,
    pub process: Option<String>,
    pub exposure: ExposureDto,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ServerAuditDto {
    pub complete: bool,
    pub firewall: SafetyDto,
    pub root_login: SafetyDto,
    pub password_login: SafetyDto,
    pub intrusion_guard: SafetyDto,
    pub automatic_updates: SafetyDto,
    pub updates: SafetyDto,
    pub pending_updates: Option<u64>,
    pub security_updates: Option<u64>,
    pub reboot_required: bool,
    pub ports: Vec<OpenPortDto>,
}

impl From<Safety> for SafetyDto {
    fn from(safety: Safety) -> Self {
        match safety {
            Safety::Good => Self::Good,
            Safety::Warning => Self::Warning,
            Safety::Risk => Self::Risk,
            Safety::Unknown => Self::Unknown,
        }
    }
}

impl From<Exposure> for ExposureDto {
    fn from(exposure: Exposure) -> Self {
        match exposure {
            Exposure::Expected => Self::Expected,
            Exposure::Internal => Self::Internal,
            Exposure::Unusual => Self::Unusual,
            Exposure::Dangerous => Self::Dangerous,
        }
    }
}

impl From<OpenPort> for OpenPortDto {
    fn from(port: OpenPort) -> Self {
        Self {
            protocol: port.protocol,
            port: port.port,
            process: port.process,
            exposure: port.exposure.into(),
        }
    }
}

impl From<HardeningReport> for ServerAuditDto {
    fn from(report: HardeningReport) -> Self {
        Self {
            complete: report.complete,
            firewall: report.firewall.into(),
            root_login: report.root_login.into(),
            password_login: report.password_login.into(),
            intrusion_guard: report.intrusion_guard.into(),
            automatic_updates: report.automatic_updates.into(),
            updates: report.updates.into(),
            pending_updates: report.pending_updates,
            security_updates: report.security_updates,
            reboot_required: report.reboot_required,
            ports: report.ports.into_iter().map(Into::into).collect(),
        }
    }
}
