use std::sync::Arc;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::NotificationRepo;
use ferrodock_db::notifications::ChannelRecord;
use ferrodock_infra::notify::Notifier;
use serde_json::json;
use time::OffsetDateTime;

use super::model::{ChannelInput, ChannelSettings, Language, NotificationChannel, settings_of};
use super::{channel, render, validate};
use crate::audit::{Actor, AuditLog};
use crate::auth::{Principal, Role};
use crate::text::clean_name;

const MAX_CHANNELS: usize = 20;

#[derive(Clone)]
pub struct NotificationService {
    pub(super) repo: Arc<dyn NotificationRepo>,
    pub(super) secrets: SecretBox,
    pub(super) notifier: Notifier,
    pub(super) public_url: Option<String>,
    audit: AuditLog,
}

impl std::fmt::Debug for NotificationService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NotificationService")
    }
}

fn name_taken(error: AppError) -> AppError {
    if error.code() == "ALREADY_EXISTS" {
        AppError::conflict("NOTIFICATION_CHANNEL_EXISTS")
    } else {
        error
    }
}

impl NotificationService {
    pub fn new(
        repo: Arc<dyn NotificationRepo>,
        secrets: SecretBox,
        notifier: Notifier,
        audit: AuditLog,
    ) -> Self {
        Self {
            repo,
            secrets,
            notifier,
            public_url: None,
            audit,
        }
    }

    #[must_use]
    pub fn with_public_url(mut self, public_url: Option<String>) -> Self {
        self.public_url = public_url;
        self
    }

    pub async fn list(&self, principal: &Principal) -> AppResult<Vec<NotificationChannel>> {
        principal.require(Role::Admin)?;
        let records = self.repo.channels(principal.organization_id).await?;
        records.into_iter().map(TryInto::try_into).collect()
    }

    pub async fn create(
        &self,
        actor: Actor<'_>,
        input: ChannelInput,
    ) -> AppResult<NotificationChannel> {
        actor.principal.require(Role::Admin)?;
        let organization_id = actor.principal.organization_id;
        if self.repo.channels(organization_id).await?.len() >= MAX_CHANNELS {
            return Err(
                AppError::validation("NOTIFICATION_CHANNEL_LIMIT").with_param("max", MAX_CHANNELS)
            );
        }
        self.save(actor, input, None, "notification_channel.created")
            .await
    }

    pub async fn update(
        &self,
        actor: Actor<'_>,
        id: Id,
        input: ChannelInput,
    ) -> AppResult<NotificationChannel> {
        actor.principal.require(Role::Admin)?;
        let current = self.owned(actor.principal, id).await?;
        self.save(actor, input, Some(current), "notification_channel.updated")
            .await
    }

    pub async fn delete(&self, actor: Actor<'_>, id: Id) -> AppResult<()> {
        actor.principal.require(Role::Admin)?;
        let current = self.owned(actor.principal, id).await?;
        self.repo
            .delete_channel(actor.principal.organization_id, id)
            .await?;
        let metadata = json!({ "name": current.name });
        self.audit
            .change(actor, "notification_channel.deleted", id, metadata)
            .await;
        Ok(())
    }

    pub async fn send_test(&self, principal: &Principal, id: Id) -> AppResult<()> {
        principal.require(Role::Admin)?;
        let record = self.owned(principal, id).await?;
        let target = channel::open(&record, &self.secrets)?;
        let language = Language::parse(&record.locale);
        let message = render::test_message(language, self.public_url.as_deref());
        let sent = self.notifier.send(&target, &message).await;
        let code = sent.as_ref().err().map(AppError::code);
        self.repo.record_delivery(id, code).await?;
        sent
    }

    async fn save(
        &self,
        actor: Actor<'_>,
        input: ChannelInput,
        current: Option<ChannelRecord>,
        action: &'static str,
    ) -> AppResult<NotificationChannel> {
        let settings = validate::settings(&input.settings)?;
        let mut events = input.events.clone();
        events.sort_by_key(|event| event.as_str());
        events.dedup();
        let record = ChannelRecord {
            id: current.as_ref().map_or_else(Id::new, |record| record.id),
            organization_id: actor.principal.organization_id,
            name: clean_name(&input.name, "NOTIFICATION_NAME_INVALID")?,
            secret_enc: self.sealed_secret(&settings, &input, current.as_ref())?,
            settings: serde_json::to_value(&settings).map_err(AppError::internal)?,
            events: events
                .iter()
                .map(|event| event.as_str().to_owned())
                .collect(),
            locale: input.language.as_str().to_owned(),
            enabled: input.enabled,
            last_error_code: None,
            last_sent_at: current.as_ref().and_then(|record| record.last_sent_at),
            created_at: current.map_or_else(OffsetDateTime::now_utc, |record| record.created_at),
        };
        self.repo
            .save_channel(record.clone())
            .await
            .map_err(name_taken)?;
        let metadata = json!({
            "name": record.name,
            "kind": settings.kind(),
            "events": record.events,
            "enabled": record.enabled,
        });
        self.audit.change(actor, action, record.id, metadata).await;
        record.try_into()
    }

    fn sealed_secret(
        &self,
        settings: &ChannelSettings,
        input: &ChannelInput,
        current: Option<&ChannelRecord>,
    ) -> AppResult<Option<String>> {
        let required = || AppError::validation("NOTIFICATION_SECRET_REQUIRED");
        let sealed = match input.secret.as_deref().map(|secret| secret.trim()) {
            Some("") => None,
            Some(secret) => {
                validate::secret(settings, secret)?;
                Some(self.secrets.encrypt(secret.as_bytes())?)
            }
            None => match current {
                Some(record) if record.secret_enc.is_some() => {
                    if !settings_of(record)?.sends_secret_to_same_place(settings) {
                        return Err(required());
                    }
                    record.secret_enc.clone()
                }
                _ => None,
            },
        };
        if sealed.is_none() && settings.needs_secret() {
            return Err(required());
        }
        Ok(sealed)
    }

    async fn owned(&self, principal: &Principal, id: Id) -> AppResult<ChannelRecord> {
        self.repo
            .channel(principal.organization_id, id)
            .await?
            .ok_or_else(|| AppError::not_found("NOTIFICATION_CHANNEL_NOT_FOUND"))
    }
}
