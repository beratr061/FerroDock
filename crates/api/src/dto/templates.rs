use ferrodock_domain::templates::{
    AddressChoice, InstallInput, TemplateAddress, TemplateDetail, TemplateSummary,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Serialize, ToSchema)]
pub struct TemplateDto {
    pub id: String,
    pub name: String,
    pub slogan: String,
    pub category: String,
    pub tags: Vec<String>,
    pub documentation: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TemplateAddressDto {
    pub service: String,
    pub port: Option<u16>,
    pub path: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TemplateSettingDto {
    pub key: String,
    pub default: Option<String>,
    pub required: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TemplateDetailDto {
    pub template: TemplateDto,
    pub compose: String,
    pub addresses: Vec<TemplateAddressDto>,
    pub settings: Vec<TemplateSettingDto>,
    pub wants_host_access: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct AddressChoiceRequest {
    pub service: String,
    pub port: u16,
    pub path: Option<String>,
    pub host: Option<String>,
    #[serde(default)]
    pub https: bool,
}

#[derive(Deserialize, ToSchema)]
pub struct TemplateSettingRequest {
    pub key: String,
    pub value: String,
}

impl std::fmt::Debug for TemplateSettingRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TemplateSettingRequest")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct InstallTemplateRequest {
    pub template_id: String,
    pub name: String,
    pub server_id: Option<Uuid>,
    #[serde(default)]
    pub addresses: Vec<AddressChoiceRequest>,
    #[serde(default)]
    pub settings: Vec<TemplateSettingRequest>,
}

impl From<TemplateSummary> for TemplateDto {
    fn from(template: TemplateSummary) -> Self {
        Self {
            id: template.id,
            name: template.name,
            slogan: template.slogan,
            category: template.category,
            tags: template.tags,
            documentation: template.documentation,
        }
    }
}

impl From<TemplateAddress> for TemplateAddressDto {
    fn from(address: TemplateAddress) -> Self {
        Self {
            service: address.service,
            port: address.port,
            path: address.path,
        }
    }
}

impl From<TemplateDetail> for TemplateDetailDto {
    fn from(detail: TemplateDetail) -> Self {
        Self {
            template: detail.summary.into(),
            compose: detail.compose,
            addresses: detail.addresses.into_iter().map(Into::into).collect(),
            settings: detail
                .settings
                .into_iter()
                .map(|setting| TemplateSettingDto {
                    key: setting.key,
                    default: setting.default,
                    required: setting.required,
                })
                .collect(),
            wants_host_access: detail.wants_host_access,
        }
    }
}

impl From<InstallTemplateRequest> for InstallInput {
    fn from(request: InstallTemplateRequest) -> Self {
        Self {
            template_id: request.template_id,
            name: request.name,
            server_id: request.server_id.map(Into::into),
            addresses: request
                .addresses
                .into_iter()
                .map(|address| AddressChoice {
                    service: address.service,
                    port: address.port,
                    path: address.path,
                    host: address.host,
                    https: address.https,
                })
                .collect(),
            settings: request
                .settings
                .into_iter()
                .map(|setting| (setting.key, setting.value))
                .collect(),
        }
    }
}
