use ferrodock_domain::domains::{BasicAuthInput, DnsReport, DnsVerdict, Domain, NewDomainInput};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use super::Password;
use super::domain_options::DomainOptionsDto;

#[derive(Debug, Serialize, ToSchema)]
pub struct DomainDto {
    pub id: Uuid,
    pub host: String,
    pub path_prefix: String,
    pub container_port: u16,
    pub https: bool,
    pub service: Option<String>,
    pub basic_auth_user: Option<String>,
    pub options: DomainOptionsDto,
    pub maintenance: bool,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: OffsetDateTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DomainListDto {
    pub proxy_enabled: bool,
    pub suggested_host: Option<String>,
    pub domains: Vec<DomainDto>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateDomainRequest {
    pub host: String,
    pub path_prefix: Option<String>,
    pub container_port: u16,
    pub https: Option<bool>,
    pub service: Option<String>,
    pub basic_auth: Option<BasicAuthRequest>,
    #[serde(default)]
    pub options: DomainOptionsDto,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct MaintenanceRequest {
    pub on: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateDomainRequest {
    #[serde(flatten)]
    pub domain: CreateDomainRequest,
    #[serde(default)]
    pub keep_basic_auth: bool,
}

impl From<CreateDomainRequest> for NewDomainInput {
    fn from(request: CreateDomainRequest) -> Self {
        Self {
            host: request.host,
            path_prefix: request.path_prefix,
            container_port: request.container_port,
            https: request.https.unwrap_or(true),
            service: request.service,
            basic_auth: request.basic_auth.map(|auth| BasicAuthInput {
                username: auth.username,
                password: auth.password.into_inner(),
            }),
            options: request.options.into(),
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct BasicAuthRequest {
    pub username: String,
    #[schema(value_type = String, format = Password)]
    pub password: Password,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum DnsVerdictDto {
    PointsHere,
    PointsElsewhere,
    Proxied,
    Unresolved,
    Unverified,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct DnsCheckDto {
    pub verdict: DnsVerdictDto,
    pub addresses: Vec<String>,
}

impl From<Domain> for DomainDto {
    fn from(domain: Domain) -> Self {
        Self {
            id: domain.id.as_uuid(),
            host: domain.host,
            path_prefix: domain.path_prefix,
            container_port: domain.container_port,
            https: domain.https,
            service: domain.service,
            basic_auth_user: domain.basic_auth_user,
            options: domain.options.into(),
            maintenance: domain.maintenance,
            created_at: domain.created_at,
        }
    }
}

impl From<DnsReport> for DnsCheckDto {
    fn from(report: DnsReport) -> Self {
        Self {
            verdict: match report.verdict {
                DnsVerdict::PointsHere => DnsVerdictDto::PointsHere,
                DnsVerdict::PointsElsewhere => DnsVerdictDto::PointsElsewhere,
                DnsVerdict::Proxied => DnsVerdictDto::Proxied,
                DnsVerdict::Unresolved => DnsVerdictDto::Unresolved,
                DnsVerdict::Unverified => DnsVerdictDto::Unverified,
            },
            addresses: report.addresses.iter().map(ToString::to_string).collect(),
        }
    }
}
