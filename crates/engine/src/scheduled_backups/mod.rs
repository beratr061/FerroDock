mod database;
mod notice;
mod pipeline;
mod retention;
mod volume;
mod work;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use ferrodock_core::crypto::SecretBox;
use ferrodock_core::events::EventBus;
use ferrodock_core::{AppResult, Id};
use ferrodock_db::backups::{BACKUP_RESTORE_JOB, BACKUP_RUN_JOB, RunOutcome};
use ferrodock_db::jobs::JobRecord;
use ferrodock_db::{
    ApplicationRepo, BackupDestinationRepo, BackupPolicyRepo, BackupRunRepo, DatabaseRepo,
};
use ferrodock_domain::servers::Fleet;
use tokio_util::sync::CancellationToken;

use self::work::Work;
use crate::jobs::{JobHandler, payload_id};

const CANCEL_GRACE: Duration = Duration::from_secs(45);

#[derive(Clone)]
pub struct BackupJobContext {
    pub fleet: Fleet,
    pub databases: Arc<dyn DatabaseRepo>,
    pub applications: Arc<dyn ApplicationRepo>,
    pub destinations: Arc<dyn BackupDestinationRepo>,
    pub policies: Arc<dyn BackupPolicyRepo>,
    pub runs: Arc<dyn BackupRunRepo>,
    pub secrets: SecretBox,
    pub events: Arc<dyn EventBus>,
    pub local_root: PathBuf,
    pub time_limit: Duration,
}

impl std::fmt::Debug for BackupJobContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("BackupJobContext")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operation {
    Backup,
    Restore,
}

#[derive(Debug, Clone)]
pub struct ScheduledBackupHandler {
    ctx: Arc<BackupJobContext>,
    operation: Operation,
}

impl ScheduledBackupHandler {
    pub fn backups(ctx: BackupJobContext) -> Self {
        Self {
            ctx: Arc::new(ctx),
            operation: Operation::Backup,
        }
    }

    #[must_use]
    pub fn restores(&self) -> Self {
        Self {
            ctx: self.ctx.clone(),
            operation: Operation::Restore,
        }
    }

    async fn execute(
        &self,
        job: &JobRecord,
        id: Id,
        cancel: CancellationToken,
    ) -> AppResult<RunOutcome> {
        let work = Work::load(&self.ctx, job, id, cancel).await?;
        self.ctx.runs.start_run(id).await?;
        match self.operation {
            Operation::Backup => work.back_up().await,
            Operation::Restore => work.restore().await,
        }
    }

    async fn settle(&self, job: &JobRecord, id: Id, outcome: RunOutcome) {
        if let Err(error) = self.ctx.runs.finish_run(id, outcome.clone()).await {
            tracing::warn!(code = error.code(), "backup run not updated");
        }
        if self.operation == Operation::Backup && outcome.status != "cancelled" {
            self.announce(job, id, &outcome).await;
        }
    }

    async fn announce(&self, job: &JobRecord, id: Id, outcome: &RunOutcome) {
        if let Err(error) = self.ctx.announce(job, id, outcome).await {
            tracing::warn!(code = error.code(), "backup result not announced");
        }
    }
}

#[async_trait]
impl JobHandler for ScheduledBackupHandler {
    fn kind(&self) -> &'static str {
        match self.operation {
            Operation::Backup => BACKUP_RUN_JOB,
            Operation::Restore => BACKUP_RESTORE_JOB,
        }
    }

    async fn run(&self, job: &JobRecord, cancel: CancellationToken) -> AppResult<()> {
        let id = payload_id(job, "run_id")?;
        let result = self.execute(job, id, cancel.clone()).await;
        let outcome = match &result {
            Ok(outcome) => outcome.clone(),
            Err(_) if cancel.is_cancelled() => RunOutcome::cancelled(),
            Err(error) => RunOutcome::failed(error.code()),
        };
        self.settle(job, id, outcome).await;
        result.map(|_| ())
    }

    async fn recover(&self, job: &JobRecord) -> AppResult<()> {
        let id = payload_id(job, "run_id")?;
        self.settle(job, id, RunOutcome::failed("JOB_INTERRUPTED"))
            .await;
        Ok(())
    }

    fn cancel_grace(&self) -> Option<Duration> {
        (self.operation == Operation::Backup).then_some(CANCEL_GRACE)
    }
}
