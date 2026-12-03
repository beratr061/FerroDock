use std::net::IpAddr;
use std::sync::Arc;

use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::ApplicationRecord;
use ferrodock_db::domains::{DomainRecord, NewDomain};
use ferrodock_db::{ApplicationRepo, DomainRepo};
use ferrodock_infra::proxy::{DnsReport, check_dns};
use serde_json::json;

use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};
use crate::servers::{Fleet, Placement};

use super::basic_auth::{BasicAuthCredential, hash_credential};
use super::input::{NewDomainInput, alias_host, build};
use super::routes::publish_routes;

#[derive(Debug, Clone, Default)]
pub struct DomainSettings {
    pub public_ip: Option<IpAddr>,
    pub panel_host: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Routing {
    pub proxy_enabled: bool,
    pub suggested_host: Option<String>,
}

#[derive(Clone)]
pub struct DomainService {
    pub(super) domains: Arc<dyn DomainRepo>,
    pub(super) applications: Arc<dyn ApplicationRepo>,
    pub(super) fleet: Fleet,
    settings: DomainSettings,
    pub(super) audit: AuditLog,
}

impl std::fmt::Debug for DomainService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DomainService")
    }
}

pub(super) fn taken(error: AppError) -> AppError {
    if error.code() == "ALREADY_EXISTS" {
        AppError::conflict("DOMAIN_TAKEN")
    } else {
        error
    }
}

fn kept_credential(record: &DomainRecord) -> Option<BasicAuthCredential> {
    record
        .basic_auth_user
        .clone()
        .zip(record.basic_auth_hash.clone())
        .map(|(username, hash)| BasicAuthCredential { username, hash })
}

impl DomainService {
    pub fn new(
        repos: (Arc<dyn DomainRepo>, Arc<dyn ApplicationRepo>),
        fleet: Fleet,
        settings: DomainSettings,
        audit: AuditLog,
    ) -> Self {
        let (domains, applications) = repos;
        Self {
            domains,
            applications,
            fleet,
            settings,
            audit,
        }
    }

    pub async fn list(
        &self,
        principal: &Principal,
        application_id: Id,
    ) -> AppResult<Vec<DomainRecord>> {
        self.owned(principal, application_id).await?;
        self.domains.list(application_id).await
    }

    pub async fn routing(&self, principal: &Principal, application_id: Id) -> AppResult<Routing> {
        let application = self.owned(principal, application_id).await?;
        let placement = self.fleet.placement(application.server_id).await?;
        Ok(Routing {
            proxy_enabled: placement.proxy_enabled,
            suggested_host: self.host_on(&application, &placement),
        })
    }

    pub(super) fn host_on(
        &self,
        application: &ApplicationRecord,
        placement: &Placement,
    ) -> Option<String> {
        match self.public_ip(application.server_id, placement) {
            Some(IpAddr::V4(ip)) => Some(format!("{}.{ip}.sslip.io", application.slug)),
            _ => None,
        }
    }

    fn public_ip(&self, server_id: Option<Id>, placement: &Placement) -> Option<IpAddr> {
        match server_id {
            Some(_) => placement.address.as_deref()?.parse().ok(),
            None => self.settings.public_ip,
        }
    }

    pub async fn add(
        &self,
        actor: Actor<'_>,
        application_id: Id,
        input: NewDomainInput,
    ) -> AppResult<DomainRecord> {
        actor.principal.require(Role::Developer)?;
        let application = self.owned(actor.principal, application_id).await?;
        let credential = hash_credential(input.basic_auth.clone()).await?;
        let domain = build(
            &application,
            (Id::new(), application_id),
            &input,
            credential,
        )?;
        self.ensure_allowed(&domain)?;
        let record = self.domains.create(domain).await.map_err(taken)?;
        self.sync(&application).await?;
        let metadata = json!({ "application_id": application_id, "host": record.host });
        self.audit
            .change(actor, "domain.created", record.id, metadata)
            .await;
        Ok(record)
    }

    pub async fn update(
        &self,
        actor: Actor<'_>,
        ids: (Id, Id),
        input: NewDomainInput,
        keep_basic_auth: bool,
    ) -> AppResult<DomainRecord> {
        actor.principal.require(Role::Developer)?;
        let (application_id, id) = ids;
        let application = self.owned(actor.principal, application_id).await?;
        let current = self.find(application_id, id).await?;
        let credential = match (
            hash_credential(input.basic_auth.clone()).await?,
            keep_basic_auth,
        ) {
            (Some(fresh), _) => Some(fresh),
            (None, true) => kept_credential(&current),
            (None, false) => None,
        };
        let domain = build(&application, (id, application_id), &input, credential)?;
        self.ensure_allowed(&domain)?;
        let record = self
            .domains
            .update(domain)
            .await
            .map_err(taken)?
            .ok_or_else(|| AppError::not_found("DOMAIN_NOT_FOUND"))?;
        self.sync(&application).await?;
        let metadata = json!({ "application_id": application_id, "host": record.host });
        self.audit
            .change(actor, "domain.updated", record.id, metadata)
            .await;
        Ok(record)
    }

    pub async fn remove(&self, actor: Actor<'_>, application_id: Id, id: Id) -> AppResult<()> {
        actor.principal.require(Role::Developer)?;
        let application = self.owned(actor.principal, application_id).await?;
        if !self.domains.delete(application_id, id).await? {
            return Err(AppError::not_found("DOMAIN_NOT_FOUND"));
        }
        self.sync(&application).await?;
        self.release_maintenance_page(application.server_id).await?;
        let metadata = json!({ "application_id": application_id });
        self.audit
            .change(actor, "domain.deleted", id, metadata)
            .await;
        Ok(())
    }

    pub async fn check(
        &self,
        principal: &Principal,
        application_id: Id,
        id: Id,
    ) -> AppResult<DnsReport> {
        let application = self.owned(principal, application_id).await?;
        let domain = self.find(application_id, id).await?;
        let placement = self.fleet.placement(application.server_id).await?;
        let expected = self.public_ip(application.server_id, &placement);
        Ok(check_dns(&domain.host, expected).await)
    }

    pub(super) fn ensure_allowed(&self, domain: &NewDomain) -> AppResult<()> {
        let panel = self.settings.panel_host.as_deref();
        let alias = domain
            .options
            .redirect_www
            .then(|| alias_host(&domain.host));
        if panel.is_some() && (panel == Some(domain.host.as_str()) || panel == alias.as_deref()) {
            return Err(AppError::conflict("DOMAIN_RESERVED"));
        }
        Ok(())
    }

    pub(super) async fn find(&self, application_id: Id, id: Id) -> AppResult<DomainRecord> {
        self.domains
            .list(application_id)
            .await?
            .into_iter()
            .find(|domain| domain.id == id)
            .ok_or_else(|| AppError::not_found("DOMAIN_NOT_FOUND"))
    }

    pub(super) async fn sync(&self, application: &ApplicationRecord) -> AppResult<()> {
        let domains = self.domains.list(application.id).await?;
        let host = self.fleet.host(application.server_id).await?;
        publish_routes(&host.proxy, application, domains)
            .await
            .map_err(|error| AppError::validation("PROXY_WRITE_FAILED").with_source(error))
    }

    pub(super) async fn owned(
        &self,
        principal: &Principal,
        id: Id,
    ) -> AppResult<ApplicationRecord> {
        self.applications
            .find(principal.organization_id, id)
            .await?
            .ok_or_else(|| AppError::not_found("APPLICATION_NOT_FOUND"))
    }
}
