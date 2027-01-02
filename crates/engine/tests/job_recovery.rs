use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::JobQueue;
use ferrodock_db::jobs::{JobRecord, JobStatus, NewJob};
use ferrodock_db::pg::PgStore;
use ferrodock_engine::jobs::{JobHandler, JobRunner, JobSignal, RunnerConfig};
use sqlx::PgPool;
use tokio_util::sync::CancellationToken;

const QUEUE: &str = "server:local";
const STOPPING_TAKES: Duration = Duration::from_millis(700);

#[derive(Clone, Default)]
struct Calls(Arc<Mutex<Vec<String>>>);

impl Calls {
    fn add(&self, call: &str) {
        let mut calls = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        calls.push(call.to_owned());
    }

    fn all(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

struct Recorder {
    calls: Calls,
    grace: Option<Duration>,
}

#[async_trait]
impl JobHandler for Recorder {
    fn kind(&self) -> &'static str {
        "recorded"
    }

    async fn run(&self, _job: &JobRecord, cancel: CancellationToken) -> AppResult<()> {
        cancel.cancelled().await;
        tokio::time::sleep(STOPPING_TAKES).await;
        self.calls.add("restored");
        Err(AppError::validation("STOPPED"))
    }

    async fn recover(&self, job: &JobRecord) -> AppResult<()> {
        self.calls.add(&format!(
            "recover {}",
            job.error_code.as_deref().unwrap_or("-")
        ));
        Err(AppError::validation("DOCKER_UNAVAILABLE"))
    }

    async fn finished(&self, _job: &JobRecord) {
        self.calls.add("finished");
    }

    fn cancel_grace(&self) -> Option<Duration> {
        self.grace
    }
}

fn start(store: &Arc<PgStore>, grace: Option<Duration>) -> (Calls, CancellationToken) {
    let config = RunnerConfig {
        queue: QUEUE.to_owned(),
        worker_id: "test".to_owned(),
        concurrency: 2,
        poll_interval: Duration::from_millis(50),
        cancel_check_interval: Duration::from_millis(50),
        cancel_grace: Duration::from_millis(100),
        drain_timeout: Duration::from_millis(100),
    };
    let calls = Calls::default();
    let handler = Recorder {
        calls: calls.clone(),
        grace,
    };
    let runner =
        JobRunner::new(store.clone(), config, JobSignal::default()).register(Arc::new(handler));
    let shutdown = CancellationToken::new();
    tokio::spawn(runner.run(shutdown.clone()));
    (calls, shutdown)
}

async fn enqueue(store: &PgStore) -> AppResult<Id> {
    let job = NewJob {
        organization_id: None,
        kind: "recorded".to_owned(),
        queue: QUEUE.to_owned(),
        group_key: Some("app".to_owned()),
        payload: serde_json::json!({}),
    };
    store.enqueue(job).await.map(|job| job.id)
}

async fn wait_for(store: &PgStore, id: Id, wanted: JobStatus) -> AppResult<()> {
    for _ in 0..100 {
        if store
            .find(id)
            .await?
            .is_some_and(|job| job.status == wanted)
        {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Err(AppError::validation("JOB_DID_NOT_SETTLE").with_param("wanted", wanted.as_str()))
}

async fn wait_for_calls(calls: &Calls, count: usize) -> Vec<String> {
    for _ in 0..100 {
        if calls.all().len() >= count {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    calls.all()
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn an_interrupted_job_is_recovered_and_still_reports_its_end(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    enqueue(&store).await?;
    store.claim(QUEUE, "crashed-worker", 1).await?;
    let (calls, shutdown) = start(&store, None);
    assert_eq!(
        wait_for_calls(&calls, 2).await,
        ["recover JOB_INTERRUPTED", "finished"]
    );
    shutdown.cancel();
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn a_handler_can_take_longer_to_stop_safely(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let (calls, shutdown) = start(&store, Some(Duration::from_secs(10)));
    let job = enqueue(&store).await?;
    wait_for(&store, job, JobStatus::Running).await?;
    let waiting = enqueue(&store).await?;
    store.cancel_group("app").await?;
    assert!(store.group_is_running("app").await?);
    wait_for(&store, waiting, JobStatus::Cancelled).await?;
    wait_for(&store, job, JobStatus::Cancelled).await?;
    assert!(!store.group_is_running("app").await?);
    assert_eq!(wait_for_calls(&calls, 2).await, ["restored", "finished"]);
    shutdown.cancel();
    Ok(())
}
