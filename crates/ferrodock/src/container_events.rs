use std::time::Duration;

use ferrodock_infra::docker::{ContainerEvent, DockerEngine};
use ferrodock_infra::realtime::{Hub, Signal};
use futures_util::StreamExt;
use tokio_util::sync::CancellationToken;

const RETRY_DELAY: Duration = Duration::from_secs(10);
const PROXY_NAME_PREFIX: &str = "ferrodock-traefik";
const COALESCE: Duration = Duration::from_millis(300);

pub fn forward(docker: DockerEngine, hub: Hub, shutdown: CancellationToken) {
    tokio::spawn(async move {
        while !shutdown.is_cancelled() {
            relay(&docker, &hub, &shutdown).await;
            tokio::select! {
                () = shutdown.cancelled() => return,
                () = tokio::time::sleep(RETRY_DELAY) => {}
            }
        }
    });
}

fn is_proxy_start(event: &ContainerEvent) -> bool {
    event.action == "start" && event.name.starts_with(PROXY_NAME_PREFIX)
}

async fn rejoin_proxy(docker: &DockerEngine) {
    if let Err(error) = docker.rejoin_proxy().await {
        tracing::warn!(code = error.code(), "proxy not joined to isolated networks");
    }
}

async fn relay(docker: &DockerEngine, hub: &Hub, shutdown: &CancellationToken) {
    let mut events = docker.container_events();
    rejoin_proxy(docker).await;
    loop {
        let next = tokio::select! {
            () = shutdown.cancelled() => return,
            next = events.next() => next,
        };
        let Some(Ok(event)) = next else { return };
        let mut proxy_started = is_proxy_start(&event);
        let window = tokio::time::sleep(COALESCE);
        tokio::pin!(window);
        loop {
            tokio::select! {
                () = &mut window => break,
                more = events.next() => {
                    let Some(Ok(event)) = more else { return };
                    proxy_started |= is_proxy_start(&event);
                }
            }
        }
        if proxy_started {
            rejoin_proxy(docker).await;
        }
        hub.publish(None, Signal::ContainersChanged);
    }
}
