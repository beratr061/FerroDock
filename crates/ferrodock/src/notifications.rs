use std::sync::Arc;

use ferrodock_core::AppResult;
use ferrodock_core::config::AppConfig;
use ferrodock_core::crypto::SecretBox;
use ferrodock_core::events::{DomainEvent, EventBus};
use ferrodock_core::notice::Notice;
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::notifications::NotificationService;
use ferrodock_infra::notify::Notifier;
use tokio::sync::mpsc;

const PENDING_NOTICES: usize = 256;

#[derive(Debug)]
struct PanelEvents {
    notices: mpsc::Sender<Notice>,
}

impl PanelEvents {
    fn forward(&self, notice: Notice) {
        if self.notices.try_send(notice).is_err() {
            tracing::warn!("too many pending notifications; one was dropped");
        }
    }
}

impl EventBus for PanelEvents {
    fn publish(&self, event: DomainEvent) {
        tracing::info!(?event, "domain event");
        if let DomainEvent::Notice(notice) = event {
            self.forward(notice);
        }
    }
}

pub fn event_bus() -> (Arc<dyn EventBus>, mpsc::Receiver<Notice>) {
    let (notices, receiver) = mpsc::channel(PENDING_NOTICES);
    (Arc::new(PanelEvents { notices }), receiver)
}

pub fn service(
    config: &AppConfig,
    store: &PgStore,
    secrets: SecretBox,
) -> AppResult<NotificationService> {
    let notifier = Notifier::new(concat!("FerroDock/", env!("CARGO_PKG_VERSION")))?;
    let audit = AuditLog::new(Arc::new(store.clone()));
    let service = NotificationService::new(Arc::new(store.clone()), secrets, notifier, audit);
    Ok(service.with_public_url(config.public_url.clone()))
}
