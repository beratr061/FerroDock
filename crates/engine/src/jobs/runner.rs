use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use ferrodock_core::{AppError, AppResult, ErrorKind};
use ferrodock_db::JobQueue;
use ferrodock_db::jobs::{JobOutcome, JobRecord};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use super::{Activity, JobHandler, JobSignal};

const RECOVERY_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct RunnerConfig {
    pub queue: String,
    pub worker_id: String,
    pub concurrency: i64,
    pub poll_interval: Duration,
    pub cancel_check_interval: Duration,
    pub cancel_grace: Duration,
    pub drain_timeout: Duration,
}

#[derive(Clone)]
pub struct JobRunner {
    repo: Arc<dyn JobQueue>,
    handlers: Arc<HashMap<&'static str, Arc<dyn JobHandler>>>,
    signal: JobSignal,
    activity: Activity,
    config: Arc<RunnerConfig>,
    tasks: TaskTracker,
    interrupt: CancellationToken,
}

impl std::fmt::Debug for JobRunner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("JobRunner")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl JobRunner {
    pub fn new(repo: Arc<dyn JobQueue>, config: RunnerConfig, signal: JobSignal) -> Self {
        Self {
            repo,
            handlers: Arc::new(HashMap::new()),
            signal,
            activity: Activity::default(),
            config: Arc::new(config),
            tasks: TaskTracker::new(),
            interrupt: CancellationToken::new(),
        }
    }

    #[must_use]
    pub fn register(mut self, handler: Arc<dyn JobHandler>) -> Self {
        Arc::make_mut(&mut self.handlers).insert(handler.kind(), handler);
        self
    }

    #[must_use]
    pub fn reporting_to(mut self, activity: Activity) -> Self {
        self.activity = activity;
        self
    }

    pub async fn run(self, shutdown: CancellationToken) -> AppResult<()> {
        self.recover_interrupted().await?;
        while !shutdown.is_cancelled() {
            self.drain().await;
            tokio::select! {
                () = shutdown.cancelled() => {}
                () = self.signal.wait(self.config.poll_interval) => {}
            }
        }
        self.finish_running().await;
        Ok(())
    }

    async fn finish_running(&self) {
        self.tasks.close();
        let drained = tokio::time::timeout(self.config.drain_timeout, self.tasks.wait()).await;
        if drained.is_err() {
            tracing::warn!(
                running = self.tasks.len(),
                "interrupting jobs; they run again after restart"
            );
            self.interrupt.cancel();
            self.tasks.wait().await;
        }
    }

    async fn recover_interrupted(&self) -> AppResult<()> {
        for job in self.repo.fail_interrupted(&self.config.queue).await? {
            tracing::warn!(job = %job.id, kind = %job.kind, "job was interrupted by a restart");
            if let Some(handler) = self.handlers.get(job.kind.as_str()) {
                recover(handler.as_ref(), &job).await;
            }
        }
        Ok(())
    }

    async fn drain(&self) {
        let config = &self.config;
        loop {
            match self
                .repo
                .claim(&config.queue, &config.worker_id, config.concurrency)
                .await
            {
                Ok(Some(job)) => self.spawn(job, self.interrupt.child_token()),
                Ok(None) => break,
                Err(error) => {
                    tracing::warn!(code = error.code(), "job claim failed");
                    break;
                }
            }
        }
    }

    fn spawn(&self, job: JobRecord, cancel: CancellationToken) {
        let runner = self.clone();
        self.tasks.spawn(async move {
            let on_panel = job.queue == runner.config.queue;
            let active = if on_panel {
                Some(runner.activity.read().await)
            } else {
                None
            };
            let mut outcome = runner.execute(&job, cancel).await;
            if runner.interrupt.is_cancelled() && outcome == JobOutcome::Cancelled {
                outcome = runner.interrupted(&job).await;
            }
            drop(active);
            if let Err(error) = runner.repo.complete(job.id, outcome).await {
                tracing::error!(code = error.code(), job = %job.id, "job completion failed");
            }
            if let Some(handler) = runner.handlers.get(job.kind.as_str()) {
                handler.finished(&job).await;
            }
            runner.signal.notify();
        });
    }

    async fn interrupted(&self, job: &JobRecord) -> JobOutcome {
        let handler = self.handlers.get(job.kind.as_str());
        if handler.is_some_and(|handler| !handler.repeats_after_restart()) {
            return JobOutcome::Failed {
                code: "JOB_INTERRUPTED".to_owned(),
            };
        }
        if let Err(error) = self.repo.release(job.id).await {
            tracing::error!(code = error.code(), job = %job.id, "job release failed");
        }
        JobOutcome::Cancelled
    }

    async fn execute(&self, job: &JobRecord, cancel: CancellationToken) -> JobOutcome {
        let Some(handler) = self.handlers.get(job.kind.as_str()).cloned() else {
            return JobOutcome::Failed {
                code: "JOB_KIND_UNKNOWN".to_owned(),
            };
        };
        let watcher = self.watch_cancellation(job, cancel.clone());
        let grace = handler.cancel_grace().unwrap_or(self.config.cancel_grace);
        let mut work = std::pin::pin!(handler.run(job, cancel.clone()));
        let outcome = tokio::select! {
            result = &mut work => outcome_of(result, &cancel),
            () = cancel.cancelled() => {
                match tokio::time::timeout(grace, &mut work).await {
                    Ok(Ok(())) => JobOutcome::Succeeded,
                    _ => JobOutcome::Cancelled,
                }
            }
        };
        watcher.abort();
        outcome
    }

    fn watch_cancellation(
        &self,
        job: &JobRecord,
        cancel: CancellationToken,
    ) -> tokio::task::JoinHandle<()> {
        let repo = Arc::clone(&self.repo);
        let interval = self.config.cancel_check_interval;
        let id = job.id;
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(interval).await;
                if repo.cancel_requested(id).await.unwrap_or(false) {
                    cancel.cancel();
                    return;
                }
            }
        })
    }
}

async fn recover(handler: &dyn JobHandler, job: &JobRecord) {
    let recovered = tokio::time::timeout(RECOVERY_TIMEOUT, handler.recover(job))
        .await
        .unwrap_or_else(|_| {
            Err(AppError::new(
                ErrorKind::Unavailable,
                "JOB_RECOVERY_TIMED_OUT",
            ))
        });
    if let Err(error) = recovered {
        tracing::error!(code = error.code(), job = %job.id, "interrupted job not recovered");
    }
    handler.finished(job).await;
}

fn outcome_of(result: AppResult<()>, cancel: &CancellationToken) -> JobOutcome {
    match result {
        Ok(()) => JobOutcome::Succeeded,
        Err(_) if cancel.is_cancelled() => JobOutcome::Cancelled,
        Err(error) => JobOutcome::Failed {
            code: error.code().to_owned(),
        },
    }
}
