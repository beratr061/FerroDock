use std::sync::Arc;
use std::time::Duration;

use ferrodock_core::events::EventBus;
use ferrodock_db::jobs::{LOCAL_QUEUE, MAINTENANCE_QUEUE};
use ferrodock_db::pg::{JobSignals, PgStore};
use ferrodock_engine::backup::{BackupContext, BackupHandler};
use ferrodock_engine::cleanup::{CleanupContext, CleanupHandler};
use ferrodock_engine::databases::{DatabaseContext, DatabaseHandler};
use ferrodock_engine::deploy::{DeployContext, DeployHandler};
use ferrodock_engine::jobs::{JobRunner, JobSignal, RunnerConfig};
use ferrodock_engine::previews::PreviewRemovalHandler;
use ferrodock_engine::scheduled_backups::{BackupJobContext, ScheduledBackupHandler};
use ferrodock_engine::scheduled_tasks::{TaskContext, TaskHandler};
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

const RECONNECT_DELAY: Duration = Duration::from_secs(5);
const MAINTENANCE_JOBS: i64 = 4;
const DRAIN_TIMEOUT: Duration = Duration::from_secs(60);

pub struct Contexts {
    pub deploy: DeployContext,
    pub backup: BackupContext,
    pub databases: DatabaseContext,
    pub backup_jobs: BackupJobContext,
    pub tasks: TaskContext,
    pub cleanup: CleanupContext,
    pub events: Arc<dyn EventBus>,
}

fn runner(store: &PgStore, queue: &str, concurrency: i64, signal: &JobSignal) -> JobRunner {
    let config = RunnerConfig {
        queue: queue.to_owned(),
        worker_id: format!("panel-{}", std::process::id()),
        concurrency,
        poll_interval: Duration::from_secs(5),
        cancel_check_interval: Duration::from_secs(2),
        cancel_grace: Duration::from_secs(15),
        drain_timeout: DRAIN_TIMEOUT,
    };
    JobRunner::new(Arc::new(store.clone()), config, signal.clone())
}

pub fn start(
    store: &PgStore,
    contexts: Contexts,
    concurrency: u32,
    shutdown: &CancellationToken,
) -> [JoinHandle<()>; 2] {
    let signals = [JobSignal::default(), JobSignal::default()];
    let backups = ScheduledBackupHandler::backups(contexts.backup_jobs);
    let panel_backups = BackupHandler::new(contexts.backup, contexts.events);
    let concurrency = i64::from(concurrency.max(1));
    let previews = PreviewRemovalHandler(crate::git::remover(store, &contexts.deploy));
    let work = runner(store, LOCAL_QUEUE, concurrency, &signals[0])
        .reporting_to(contexts.cleanup.activity.clone())
        .register(Arc::new(DeployHandler::new(contexts.deploy)))
        .register(Arc::new(previews))
        .register(Arc::new(panel_backups))
        .register(Arc::new(DatabaseHandler::new(contexts.databases)))
        .register(Arc::new(backups.restores()))
        .register(Arc::new(backups));
    let upkeep = runner(store, MAINTENANCE_QUEUE, MAINTENANCE_JOBS, &signals[1])
        .register(Arc::new(TaskHandler::new(contexts.tasks)))
        .register(Arc::new(CleanupHandler::new(contexts.cleanup)));
    tokio::spawn(forward_signals(store.clone(), signals, shutdown.clone()));
    [work, upkeep].map(|runner| tokio::spawn(supervise(runner, shutdown.clone())))
}

async fn supervise(runner: JobRunner, shutdown: CancellationToken) {
    if let Err(error) = runner.run(shutdown).await {
        tracing::error!(code = error.code(), "job runner stopped");
    }
}

async fn forward_signals(store: PgStore, signals: [JobSignal; 2], shutdown: CancellationToken) {
    while !shutdown.is_cancelled() {
        listen_once(&store, &signals, &shutdown).await;
        pause(&shutdown).await;
    }
}

async fn listen_once(store: &PgStore, signals: &[JobSignal], shutdown: &CancellationToken) {
    match store.job_signals().await {
        Ok(listener) => relay(listener, signals, shutdown).await,
        Err(error) => tracing::warn!(code = error.code(), "job signal listener unavailable"),
    }
}

async fn pause(shutdown: &CancellationToken) {
    tokio::select! {
        () = shutdown.cancelled() => {}
        () = tokio::time::sleep(RECONNECT_DELAY) => {}
    }
}

async fn relay(mut listener: JobSignals, signals: &[JobSignal], shutdown: &CancellationToken) {
    loop {
        tokio::select! {
            () = shutdown.cancelled() => return,
            next = listener.next() => {
                if next.is_err() {
                    return;
                }
                signals.iter().for_each(JobSignal::notify);
            }
        }
    }
}
