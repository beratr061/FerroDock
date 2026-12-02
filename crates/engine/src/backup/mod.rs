mod archive;
mod files;

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use ferrodock_core::archive::Entry;
use ferrodock_core::crypto::SecretBox;
use ferrodock_core::events::{DomainEvent, EventBus};
use ferrodock_core::notice::{Notice, NoticeField, NoticeKind};
use ferrodock_core::{AppError, AppResult};
use ferrodock_db::jobs::{JobRecord, PANEL_BACKUP_JOB};
use ferrodock_infra::backup_store::{BackupFile, BackupStore};
use ferrodock_infra::docker::{DatabaseTarget, DockerEngine};
use time::OffsetDateTime;
use tokio_util::sync::CancellationToken;

use self::archive::{DATABASE, Manifest};
use crate::jobs::JobHandler;
use crate::units::readable_size;

const CONTROL_PLANE_PROJECT: &str = "ferrodock";
const DATABASE_SERVICE: &str = "postgres";
const SUBJECT: &str = "FerroDock";

#[derive(Debug, Clone)]
pub struct DatabaseLocator {
    pub container: Option<String>,
    pub user: String,
    pub database: String,
}

#[derive(Debug, Clone)]
pub struct BackupContext {
    pub docker: DockerEngine,
    pub secrets: SecretBox,
    pub store: BackupStore,
    pub database: DatabaseLocator,
    pub proxy_dir: Option<PathBuf>,
    pub data_dir: PathBuf,
    pub retention: usize,
}

#[derive(Debug, Clone)]
pub struct RestoreSummary {
    pub version: String,
    pub created_at: OffsetDateTime,
    pub files: usize,
}

impl BackupContext {
    async fn target(&self) -> AppResult<DatabaseTarget> {
        let container = match &self.database.container {
            Some(container) => Some(container.clone()),
            None => {
                self.docker
                    .compose_service_container(CONTROL_PLANE_PROJECT, DATABASE_SERVICE)
                    .await?
            }
        };
        Ok(DatabaseTarget {
            container: container
                .ok_or_else(|| AppError::validation("BACKUP_DATABASE_NOT_FOUND"))?,
            user: self.database.user.clone(),
            database: self.database.database.clone(),
        })
    }

    pub async fn create(&self) -> AppResult<BackupFile> {
        let dump = self.docker.pg_dump(&self.target().await?).await?;
        let mut entries = vec![Entry {
            name: DATABASE.to_owned(),
            data: dump,
        }];
        entries.extend(files::collect(self.proxy_dir.as_deref(), &self.data_dir).await?);
        let now = OffsetDateTime::now_utc();
        let manifest = Manifest {
            format: 1,
            version: env!("CARGO_PKG_VERSION").to_owned(),
            created_at: now,
        };
        let sealed = archive::seal(&self.secrets, &manifest, entries)?;
        let file = self.store.write(now, &sealed).await?;
        let removed = self.store.prune(self.retention).await?;
        tracing::info!(name = %file.name, size = file.size, removed, "panel backup written");
        Ok(file)
    }

    pub async fn restore(&self, bytes: &[u8]) -> AppResult<RestoreSummary> {
        let (manifest, entries) = archive::open(&self.secrets, bytes)?;
        archive::ensure_compatible(&manifest, env!("CARGO_PKG_VERSION"))?;
        let (database, others): (Vec<Entry>, Vec<Entry>) = entries
            .into_iter()
            .partition(|entry| entry.name == DATABASE);
        let dump = database
            .into_iter()
            .next()
            .ok_or_else(|| AppError::validation("BACKUP_ARCHIVE_INVALID"))?;
        self.docker
            .pg_restore(&self.target().await?, dump.data)
            .await?;
        let files = files::restore(&others, self.proxy_dir.as_deref(), &self.data_dir).await?;
        Ok(RestoreSummary {
            version: manifest.version,
            created_at: manifest.created_at,
            files,
        })
    }
}

#[derive(Clone)]
pub struct BackupHandler {
    context: BackupContext,
    events: Arc<dyn EventBus>,
}

impl std::fmt::Debug for BackupHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BackupHandler")
    }
}

fn notice(result: &AppResult<BackupFile>) -> Notice {
    let notice = match result {
        Ok(file) => {
            let size = i64::try_from(file.size).unwrap_or(i64::MAX);
            Notice::new(NoticeKind::BackupSucceeded, None, SUBJECT)
                .detail(NoticeField::Size, readable_size(size))
        }
        Err(error) => Notice::new(NoticeKind::BackupFailed, None, SUBJECT)
            .error(Some(error.code().to_owned())),
    };
    notice.link("/settings/backups")
}

impl BackupHandler {
    pub fn new(context: BackupContext, events: Arc<dyn EventBus>) -> Self {
        Self { context, events }
    }
}

#[async_trait]
impl JobHandler for BackupHandler {
    fn kind(&self) -> &'static str {
        PANEL_BACKUP_JOB
    }

    async fn run(&self, _job: &JobRecord, _cancel: CancellationToken) -> AppResult<()> {
        let result = self.context.create().await;
        self.events.publish(DomainEvent::Notice(notice(&result)));
        result.map(|_| ())
    }
}
