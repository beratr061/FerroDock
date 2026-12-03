use std::collections::HashSet;
use std::time::Duration;

use ferrodock_infra::docker::{ContainerEvent, DockerEngine, EventStream};
use ferrodock_infra::realtime::{Hub, Signal};
use futures_util::StreamExt;
use tokio_util::sync::CancellationToken;

use crate::monitors::CrashMonitor;

const RETRY_DELAY: Duration = Duration::from_secs(10);
const PROXY_NAME_PREFIX: &str = "ferrodock-traefik";
const COALESCE: Duration = Duration::from_millis(300);

#[derive(Clone)]
pub struct Relay {
    pub monitor: CrashMonitor,
    pub hub: Hub,
}

#[derive(Default)]
struct Burst {
    proxy_started: bool,
    died: HashSet<String>,
}

impl Burst {
    fn add(&mut self, event: ContainerEvent) {
        self.proxy_started |= is_proxy_start(&event);
        if event.action == "die" {
            self.died.insert(event.id);
        }
    }
}

fn is_proxy_start(event: &ContainerEvent) -> bool {
    event.action == "start" && event.name.starts_with(PROXY_NAME_PREFIX)
}

async fn rejoin_proxy(docker: &DockerEngine) {
    if let Err(error) = docker.rejoin_proxy().await {
        tracing::warn!(code = error.code(), "proxy not joined to isolated networks");
    }
}

async fn next_burst(events: &mut EventStream, shutdown: &CancellationToken) -> Option<Burst> {
    let first = tokio::select! {
        () = shutdown.cancelled() => return None,
        next = events.next() => next?.ok()?,
    };
    let mut burst = Burst::default();
    burst.add(first);
    let window = tokio::time::sleep(COALESCE);
    tokio::pin!(window);
    loop {
        tokio::select! {
            () = &mut window => return Some(burst),
            more = events.next() => burst.add(more?.ok()?),
        }
    }
}

impl Relay {
    pub fn follow_panel(self, docker: DockerEngine, shutdown: CancellationToken) {
        tokio::spawn(async move {
            while !shutdown.is_cancelled() {
                self.run(&docker, &shutdown).await;
                tokio::select! {
                    () = shutdown.cancelled() => return,
                    () = tokio::time::sleep(RETRY_DELAY) => {}
                }
            }
        });
    }

    pub async fn run(&self, docker: &DockerEngine, shutdown: &CancellationToken) {
        let mut events = docker.container_events();
        rejoin_proxy(docker).await;
        while let Some(burst) = next_burst(&mut events, shutdown).await {
            if burst.proxy_started {
                rejoin_proxy(docker).await;
            }
            self.hub.publish(None, Signal::ContainersChanged);
            self.monitor.inspect(docker, burst.died).await;
        }
    }
}
