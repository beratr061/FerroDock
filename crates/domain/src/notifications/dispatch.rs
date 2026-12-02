use std::sync::Arc;
use std::time::Duration;

use ferrodock_core::notice::{Notice, NoticeKind};
use ferrodock_core::{AppError, AppResult, ErrorKind};
use ferrodock_db::notifications::ChannelRecord;
use tokio::sync::{Semaphore, mpsc};

use super::model::Language;
use super::service::NotificationService;
use super::{channel, render};

const PARALLEL_DELIVERIES: usize = 8;
const RETRY_DELAYS: [Duration; 2] = [Duration::from_secs(5), Duration::from_secs(30)];

impl NotificationService {
    pub async fn dispatch(self, mut notices: mpsc::Receiver<Notice>) {
        let slots = Arc::new(Semaphore::new(PARALLEL_DELIVERIES));
        while let Some(notice) = notices.recv().await {
            let recipients = match self.recipients(&notice).await {
                Ok(recipients) => recipients,
                Err(error) => {
                    tracing::warn!(code = error.code(), "notification not delivered");
                    continue;
                }
            };
            let notice = Arc::new(notice);
            for record in recipients {
                let Ok(slot) = slots.clone().acquire_owned().await else {
                    return;
                };
                let (service, notice) = (self.clone(), notice.clone());
                tokio::spawn(async move {
                    service.deliver(&record, &notice).await;
                    drop(slot);
                });
            }
        }
    }

    pub async fn is_wanted(&self, kind: NoticeKind) -> AppResult<bool> {
        let channels = self.repo.subscribers(None, kind.as_str()).await?;
        Ok(!channels.is_empty())
    }

    pub async fn recipients(&self, notice: &Notice) -> AppResult<Vec<ChannelRecord>> {
        let channels = self
            .repo
            .subscribers(notice.organization_id, notice.kind.as_str())
            .await?;
        if channels.is_empty() {
            return Ok(channels);
        }
        if let Some(throttle) = &notice.throttle {
            let key = format!("{}:{}", notice.kind.as_str(), throttle.key);
            if !self.repo.claim_throttle(&key, throttle.every).await? {
                return Ok(Vec::new());
            }
        }
        Ok(channels)
    }

    async fn deliver(&self, record: &ChannelRecord, notice: &Notice) {
        let sent = self.send_with_retries(record, notice).await;
        let code = sent.as_ref().err().map(AppError::code);
        let saved = self.repo.record_delivery(record.id, code).await;
        if let Some(code) = code.or(saved.err().map(|error| error.code())) {
            tracing::warn!(code, channel = %record.id, "notification not delivered or recorded");
        }
    }

    async fn send_with_retries(&self, record: &ChannelRecord, notice: &Notice) -> AppResult<()> {
        let target = channel::open(record, &self.secrets)?;
        let language = Language::parse(&record.locale);
        let message = render::message(notice, language, self.public_url.as_deref());
        for delay in RETRY_DELAYS {
            match self.notifier.send(&target, &message).await {
                Err(error) if error.kind() == ErrorKind::Unavailable => {
                    tokio::time::sleep(delay).await;
                }
                settled => return settled,
            }
        }
        self.notifier.send(&target, &message).await
    }
}
