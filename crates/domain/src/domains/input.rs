use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::ApplicationRecord;
use ferrodock_db::domains::{DomainOptions, NewDomain};
use ferrodock_infra::proxy::{normalize_host, normalize_path_prefix};

use super::basic_auth::{BasicAuthCredential, BasicAuthInput};
use super::routes::is_compose;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Certificate {
    #[default]
    LetsEncrypt,
    External,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DomainOptionsInput {
    pub strip_prefix: bool,
    pub redirect_www: bool,
    pub enabled: bool,
    pub certificate: Certificate,
}

impl Default for DomainOptionsInput {
    fn default() -> Self {
        Self {
            strip_prefix: false,
            redirect_www: false,
            enabled: true,
            certificate: Certificate::LetsEncrypt,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NewDomainInput {
    pub host: String,
    pub path_prefix: Option<String>,
    pub container_port: u16,
    pub https: bool,
    pub service: Option<String>,
    pub basic_auth: Option<BasicAuthInput>,
    pub options: DomainOptionsInput,
}

fn valid_service_name(name: &str) -> bool {
    name.len() <= 63
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.'))
}

fn compose_service(
    application: &ApplicationRecord,
    service: Option<&str>,
) -> AppResult<Option<String>> {
    let service = service.map(str::trim).filter(|value| !value.is_empty());
    match (is_compose(application), service) {
        (true, Some(name)) if valid_service_name(name) => Ok(Some(name.to_owned())),
        (true, _) => Err(AppError::validation("DOMAIN_SERVICE_REQUIRED")),
        (false, Some(_)) => Err(AppError::validation("DOMAIN_SERVICE_UNSUPPORTED")),
        (false, None) => Ok(None),
    }
}

fn options(input: DomainOptionsInput) -> DomainOptions {
    let certificate = match input.certificate {
        Certificate::LetsEncrypt => "letsencrypt",
        Certificate::External => "external",
    };
    DomainOptions {
        strip_prefix: input.strip_prefix,
        redirect_www: input.redirect_www,
        enabled: input.enabled,
        certificate: certificate.to_owned(),
    }
}

pub fn alias_host(host: &str) -> String {
    host.strip_prefix("www.")
        .map_or_else(|| format!("www.{host}"), str::to_owned)
}

pub fn build(
    application: &ApplicationRecord,
    ids: (Id, Id),
    input: &NewDomainInput,
    credential: Option<BasicAuthCredential>,
) -> AppResult<NewDomain> {
    if input.container_port == 0 {
        return Err(AppError::validation("DOMAIN_PORT_INVALID"));
    }
    let (id, application_id) = ids;
    Ok(NewDomain {
        id,
        application_id,
        host: normalize_host(&input.host)?,
        path_prefix: normalize_path_prefix(input.path_prefix.as_deref())?,
        container_port: input.container_port,
        https: input.https,
        service: compose_service(application, input.service.as_deref())?,
        basic_auth_user: credential.as_ref().map(|c| c.username.clone()),
        basic_auth_hash: credential.map(|c| c.hash),
        options: options(input.options),
    })
}

#[cfg(test)]
mod tests {
    use super::alias_host;

    #[test]
    fn pairs_apex_and_www_hosts() {
        assert_eq!(alias_host("example.com"), "www.example.com");
        assert_eq!(alias_host("www.example.com"), "example.com");
    }
}
