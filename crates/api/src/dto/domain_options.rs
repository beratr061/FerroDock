use ferrodock_domain::domains::{Certificate, DomainOptions, DomainOptionsInput};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CertificateDto {
    #[default]
    Letsencrypt,
    External,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
pub struct DomainOptionsDto {
    #[serde(default)]
    pub strip_prefix: bool,
    #[serde(default)]
    pub redirect_www: bool,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
    #[serde(default)]
    pub certificate: CertificateDto,
}

const fn enabled_by_default() -> bool {
    true
}

impl Default for DomainOptionsDto {
    fn default() -> Self {
        Self {
            strip_prefix: false,
            redirect_www: false,
            enabled: true,
            certificate: CertificateDto::Letsencrypt,
        }
    }
}

impl From<DomainOptions> for DomainOptionsDto {
    fn from(options: DomainOptions) -> Self {
        Self {
            strip_prefix: options.strip_prefix,
            redirect_www: options.redirect_www,
            enabled: options.enabled,
            certificate: if options.certificate == "external" {
                CertificateDto::External
            } else {
                CertificateDto::Letsencrypt
            },
        }
    }
}

impl From<DomainOptionsDto> for DomainOptionsInput {
    fn from(options: DomainOptionsDto) -> Self {
        Self {
            strip_prefix: options.strip_prefix,
            redirect_www: options.redirect_www,
            enabled: options.enabled,
            certificate: match options.certificate {
                CertificateDto::Letsencrypt => Certificate::LetsEncrypt,
                CertificateDto::External => Certificate::External,
            },
        }
    }
}
