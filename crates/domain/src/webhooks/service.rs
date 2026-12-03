use std::sync::Arc;

use ferrodock_core::crypto::{SecretBox, hex, random_bytes};
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::webhooks::WebhookRecord;
use ferrodock_db::{ApplicationRepo, WebhookRepo};
use serde_json::json;
use time::OffsetDateTime;

use super::delivery::{Delivery, Event, Push};
use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};
use crate::deployments::{DeploymentService, PushResult, PushTrigger, PushedRef};

#[derive(Debug, Clone)]
pub struct Webhook {
    pub created_at: OffsetDateTime,
    pub last_delivery_at: Option<OffsetDateTime>,
    pub last_outcome: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Deployed(Id),
    Ignored(&'static str),
}

impl Outcome {
    pub(super) fn label(&self) -> &'static str {
        match self {
            Self::Deployed(_) => "deployed",
            Self::Ignored(reason) => reason,
        }
    }
}

impl From<PushResult> for Outcome {
    fn from(result: PushResult) -> Self {
        match result {
            PushResult::Deployed(id) => Self::Deployed(id),
            PushResult::Ignored(reason) => Self::Ignored(reason),
        }
    }
}

#[derive(Clone)]
pub struct WebhookService {
    pub(super) webhooks: Arc<dyn WebhookRepo>,
    pub(super) applications: Arc<dyn ApplicationRepo>,
    pub(super) deployments: DeploymentService,
    pub(super) secrets: SecretBox,
    audit: AuditLog,
}

impl std::fmt::Debug for WebhookService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WebhookService")
    }
}

fn present(record: WebhookRecord) -> Webhook {
    Webhook {
        created_at: record.created_at,
        last_delivery_at: record.last_delivery_at,
        last_outcome: record.last_outcome,
    }
}

pub(super) fn rejected() -> AppError {
    AppError::unauthorized()
}

impl WebhookService {
    pub fn new(
        repos: (Arc<dyn WebhookRepo>, Arc<dyn ApplicationRepo>),
        deployments: DeploymentService,
        secrets: SecretBox,
        audit: AuditLog,
    ) -> Self {
        let (webhooks, applications) = repos;
        Self {
            webhooks,
            applications,
            deployments,
            secrets,
            audit,
        }
    }

    pub async fn get(
        &self,
        principal: &Principal,
        application_id: Id,
    ) -> AppResult<Option<Webhook>> {
        self.check_owned(principal, application_id).await?;
        Ok(self.webhooks.find(application_id).await?.map(present))
    }

    pub async fn rotate(
        &self,
        actor: Actor<'_>,
        application_id: Id,
    ) -> AppResult<(Webhook, String)> {
        actor.principal.require(Role::Developer)?;
        self.check_owned(actor.principal, application_id).await?;
        let secret = hex(&random_bytes::<32>());
        let sealed = self.secrets.encrypt(secret.as_bytes())?;
        let record = self.webhooks.save(application_id, &sealed).await?;
        self.audit
            .change(actor, "webhook.secret_created", application_id, json!({}))
            .await;
        Ok((present(record), secret))
    }

    pub async fn disable(&self, actor: Actor<'_>, application_id: Id) -> AppResult<()> {
        actor.principal.require(Role::Developer)?;
        self.check_owned(actor.principal, application_id).await?;
        if self.webhooks.remove(application_id).await? {
            self.audit
                .change(actor, "webhook.disabled", application_id, json!({}))
                .await;
        }
        Ok(())
    }

    pub async fn receive(&self, application_id: Id, delivery: Delivery<'_>) -> AppResult<Outcome> {
        let target = self
            .webhooks
            .target(application_id)
            .await?
            .ok_or_else(rejected)?;
        let secret = self.secrets.decrypt(&target.secret_enc)?;
        let secret = std::str::from_utf8(&secret).map_err(|_| rejected())?;
        if !delivery.is_signed_with(secret) {
            let _ = self
                .webhooks
                .record_delivery(application_id, "rejected")
                .await;
            return Err(rejected());
        }
        let outcome = self
            .act(target.organization_id, application_id, &delivery)
            .await?;
        self.webhooks
            .record_delivery(application_id, outcome.label())
            .await?;
        Ok(outcome)
    }

    pub(super) async fn act(
        &self,
        organization_id: Id,
        application_id: Id,
        delivery: &Delivery<'_>,
    ) -> AppResult<Outcome> {
        match delivery.event() {
            Event::Ping => return Ok(Outcome::Ignored("ping")),
            Event::Other | Event::PullRequest => return Ok(Outcome::Ignored("ignored_event")),
            Event::Push => {}
        }
        let push = delivery
            .push()
            .ok_or_else(|| AppError::validation("WEBHOOK_PAYLOAD_INVALID"))?;
        let (reference, commit) = match &push {
            Push::Branch { name, commit } => (PushedRef::Branch(name), commit),
            Push::Tag { name, commit } => (PushedRef::Tag(name), commit),
            Push::Deleted => return Ok(Outcome::Ignored("ignored_deleted")),
        };
        if delivery.skips_deployment() {
            return Ok(Outcome::Ignored("ignored_skip_ci"));
        }
        let push = PushTrigger {
            organization_id,
            application_id,
            reference,
            commit,
            changed_files: delivery.changed_files(),
        };
        self.deployments
            .deploy_from_push(push)
            .await
            .map(Outcome::from)
    }

    async fn check_owned(&self, principal: &Principal, id: Id) -> AppResult<()> {
        self.applications
            .find(principal.organization_id, id)
            .await?
            .map(|_| ())
            .ok_or_else(|| AppError::not_found("APPLICATION_NOT_FOUND"))
    }
}
