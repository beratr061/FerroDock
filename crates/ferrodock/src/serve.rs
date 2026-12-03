use std::future::IntoFuture;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use ferrodock_api::AppState;
use ferrodock_core::config::AppConfig;
use ferrodock_core::events::EventBus;
use ferrodock_core::{AppError, AppResult};
use ferrodock_db::pg::PgStore;
use ferrodock_domain::auth::AuthService;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use crate::{
    backups, cleanup, container_events, databases, jobs, log_sweep, monitoring, monitors,
    scheduled_tasks, servers, wiring,
};

const SESSION_PURGE_INTERVAL: Duration = Duration::from_secs(3600);
const HTTP_DRAIN_TIMEOUT: Duration = Duration::from_secs(10);

pub fn print_openapi() -> AppResult<()> {
    let spec = ferrodock_api::openapi_json().map_err(AppError::internal)?;
    let mut stdout = std::io::stdout().lock();
    std::io::Write::write_all(&mut stdout, spec.as_bytes()).map_err(AppError::internal)
}

pub async fn run(config: AppConfig) -> AppResult<()> {
    let wired = wiring::build(&config).await?;
    tokio::spawn(wired.state.notifications.clone().dispatch(wired.notices));
    spawn_session_purger(wired.state.auth.clone());
    let background = CancellationToken::new();
    let runners = jobs::start(
        &wired.store,
        jobs::Contexts {
            deploy: wired.deploy.clone(),
            backup: wired.backup.clone(),
            databases: wired.databases.clone(),
            backup_jobs: wired.backup_jobs.clone(),
            tasks: scheduled_tasks::context(&config, &wired.store, &wired.deploy),
            cleanup: cleanup::context(&wired.store, &wired.deploy, wired.state.updates.clone()),
            events: wired.events.clone(),
        },
        config.job_concurrency,
        &background,
    );
    schedule_upkeep(
        &config,
        (&wired.state, &wired.store),
        wired.events,
        &background,
    );
    let listener = TcpListener::bind(config.bind_addr)
        .await
        .map_err(AppError::internal)?;
    let served = serve_http(listener, wired.state).await;
    background.cancel();
    for runner in runners {
        let _ = runner.await;
    }
    wired.store.close().await;
    served?;
    Ok(())
}

fn schedule_upkeep(
    config: &AppConfig,
    (state, store): (&AppState, &PgStore),
    events: Arc<dyn EventBus>,
    background: &CancellationToken,
) {
    backups::schedule(config, Arc::new(store.clone()), background.clone());
    databases::schedule_backups(
        state.scheduled_backups.clone(),
        databases::backup_root(config),
        background.clone(),
    );
    log_sweep::schedule(
        vec![
            wiring::deployment_logs(config),
            scheduled_tasks::logs(config),
        ],
        Arc::new(store.clone()),
        background.clone(),
    );
    scheduled_tasks::schedule(state.scheduled_tasks.clone(), background.clone());
    cleanup::schedule(state.cleanup.clone(), background.clone());
    monitoring::schedule(state.monitoring.clone(), background.clone());
    monitors::watch_updates(
        state.updates.clone(),
        state.notifications.clone(),
        events.clone(),
        background.clone(),
    );
    let relay = container_events::Relay {
        monitor: monitors::CrashMonitor {
            owners: Arc::new(store.clone()),
            events,
        },
        hub: state.hub.clone(),
    };
    let docker = state.fleet.panel().docker.clone();
    relay.clone().follow_panel(docker, background.clone());
    let watch = servers::ServerWatch {
        service: state.servers.clone(),
        fleet: state.fleet.clone(),
        relay,
    };
    watch.start(background.clone());
}

async fn serve_http(listener: TcpListener, state: AppState) -> AppResult<()> {
    log_address(&listener)?;
    let app = ferrodock_api::router(state).into_make_service_with_connect_info::<SocketAddr>();
    let stopping = stop_on_signal();
    let http = axum::serve(listener, app)
        .with_graceful_shutdown(stopping.clone().cancelled_owned())
        .into_future();
    tokio::select! {
        outcome = http => outcome.map_err(AppError::internal),
        () = deadline_after(&stopping) => Ok(()),
    }
}

fn log_address(listener: &TcpListener) -> AppResult<()> {
    let address = listener.local_addr().map_err(AppError::internal)?;
    tracing::info!(%address, "ferrodock is listening");
    Ok(())
}

fn stop_on_signal() -> CancellationToken {
    let stopping = CancellationToken::new();
    let signalled = stopping.clone();
    tokio::spawn(async move {
        shutdown_signal().await;
        signalled.cancel();
    });
    stopping
}

async fn deadline_after(stopping: &CancellationToken) {
    stopping.cancelled().await;
    tokio::time::sleep(HTTP_DRAIN_TIMEOUT).await;
    tracing::warn!("closing connections that stayed open after shutdown");
}

fn spawn_session_purger(auth: AuthService) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(SESSION_PURGE_INTERVAL);
        loop {
            ticker.tick().await;
            purge_auth_state(&auth).await;
        }
    });
}

async fn purge_auth_state(auth: &AuthService) {
    log_purge("sessions", auth.purge_expired_sessions().await);
    log_purge("login_attempts", auth.purge_stale_login_attempts().await);
}

fn log_purge(kind: &'static str, result: ferrodock_core::AppResult<u64>) {
    if let Err(error) = result {
        tracing::warn!(kind, code = error.code(), "auth purge failed");
    }
}

async fn shutdown_signal() {
    let interrupt = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::warn!(%error, "ctrl-c handler failed");
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => tracing::warn!(%error, "SIGTERM handler failed"),
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {},
        () = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
