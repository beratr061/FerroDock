use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::ApplicationRecord;
use ferrodock_db::domains::{DomainRecord, NewDomain};

use super::input::{DomainOptionsInput, NewDomainInput, build};
use super::service::{DomainService, taken};

#[derive(Debug)]
pub struct PreviewAddress {
    pub host: Option<String>,
    pub container_port: u16,
    pub service: Option<String>,
    pub https: bool,
}

fn serves(domain: &DomainRecord, wanted: &NewDomain) -> bool {
    domain.host == wanted.host
        && domain.container_port == wanted.container_port
        && domain.https == wanted.https
        && domain.service == wanted.service
}

impl DomainService {
    pub async fn assign_preview(
        &self,
        application: &ApplicationRecord,
        address: PreviewAddress,
    ) -> AppResult<()> {
        let host = match address.host {
            Some(host) => host,
            None => self.free_preview_host(application).await?,
        };
        let input = NewDomainInput {
            host,
            path_prefix: None,
            container_port: address.container_port,
            https: address.https,
            service: address.service,
            basic_auth: None,
            options: DomainOptionsInput::default(),
        };
        let wanted = build(application, (Id::new(), application.id), &input, None)?;
        self.ensure_allowed(&wanted)?;
        let current = self.domains.list(application.id).await?;
        if current.iter().any(|domain| serves(domain, &wanted)) {
            return Ok(());
        }
        for domain in current {
            self.domains.delete(application.id, domain.id).await?;
        }
        self.domains.create(wanted).await.map_err(taken).map(|_| ())
    }

    pub async fn free_preview_host(&self, application: &ApplicationRecord) -> AppResult<String> {
        let placement = self.fleet.placement(application.server_id).await?;
        self.host_on(application, &placement)
            .ok_or_else(|| AppError::validation("PREVIEW_HOST_REQUIRED"))
    }
}
