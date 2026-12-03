use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use ferrodock_core::{AppError, AppResult, ErrorKind, Id};
use tokio::sync::Mutex as AsyncMutex;

use super::session::{HostFacts, Session, SshTarget};
use super::tunnel::Tunnel;

const RETRY_AFTER: Duration = Duration::from_secs(10);

#[derive(Default)]
struct Connection {
    session: Option<Arc<Session>>,
    failure: Option<(Instant, &'static str, ErrorKind)>,
}

impl Connection {
    fn current(&self) -> Option<AppResult<Arc<Session>>> {
        if let Some(session) = self.session.as_ref().filter(|session| session.is_open()) {
            return Some(Ok(session.clone()));
        }
        self.failure
            .filter(|(at, ..)| at.elapsed() < RETRY_AFTER)
            .map(|(_, code, kind)| Err(AppError::new(kind, code)))
    }
}

pub(super) struct Slot {
    pub target: SshTarget,
    pub socket: PathBuf,
    pub tunnel: AsyncMutex<Option<Tunnel>>,
    connection: AsyncMutex<Connection>,
}

#[derive(Clone)]
pub struct SshHost {
    pub(super) slot: Arc<Slot>,
}

impl std::fmt::Debug for SshHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("SshHost").field(&self.slot.target).finish()
    }
}

impl SshHost {
    pub(super) async fn session(&self) -> AppResult<Arc<Session>> {
        let mut connection = self.slot.connection.lock().await;
        if let Some(current) = connection.current() {
            return current;
        }
        match Session::connect(&self.slot.target).await {
            Ok(session) => {
                let session = Arc::new(session);
                connection.session = Some(session.clone());
                connection.failure = None;
                Ok(session)
            }
            Err(error) => {
                connection.session = None;
                connection.failure = Some((Instant::now(), error.code(), error.kind()));
                Err(error)
            }
        }
    }

    pub async fn connect(&self) -> AppResult<HostFacts> {
        Ok(self.session().await?.facts.clone())
    }

    pub fn is_root(&self) -> bool {
        self.slot.target.username == "root"
    }
}

#[derive(Clone)]
pub struct SshPool {
    sockets: PathBuf,
    hosts: Arc<Mutex<HashMap<Id, SshHost>>>,
}

impl std::fmt::Debug for SshPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SshPool")
    }
}

impl SshPool {
    pub fn new(sockets: PathBuf) -> Self {
        Self {
            sockets,
            hosts: Arc::default(),
        }
    }

    pub fn host(&self, target: SshTarget) -> SshHost {
        let mut hosts = self.hosts.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(host) = hosts
            .get(&target.id)
            .filter(|host| host.slot.target == target)
        {
            return host.clone();
        }
        let id = target.id;
        let host = self.dial(target);
        hosts.insert(id, host.clone());
        host
    }

    fn dial(&self, target: SshTarget) -> SshHost {
        let slot = Slot {
            socket: self
                .sockets
                .join(format!("{}.sock", Id::new().as_uuid().simple())),
            tunnel: AsyncMutex::default(),
            connection: AsyncMutex::default(),
            target,
        };
        SshHost {
            slot: Arc::new(slot),
        }
    }

    pub fn forget(&self, id: Id) {
        let mut hosts = self.hosts.lock().unwrap_or_else(PoisonError::into_inner);
        hosts.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use zeroize::Zeroizing;

    use super::*;

    fn target(id: Id, port: u16) -> SshTarget {
        SshTarget {
            id,
            host: "127.0.0.1".to_owned(),
            port,
            username: "root".to_owned(),
            private_key: Zeroizing::new(String::new()),
            host_key: None,
        }
    }

    #[test]
    fn connections_are_shared_until_the_target_changes() {
        let pool = SshPool::new(PathBuf::from("sockets"));
        let id = Id::new();
        let first = pool.host(target(id, 22));
        assert!(Arc::ptr_eq(&first.slot, &pool.host(target(id, 22)).slot));
        assert!(!Arc::ptr_eq(&first.slot, &pool.host(target(id, 2222)).slot));
        pool.forget(id);
        assert!(!Arc::ptr_eq(&first.slot, &pool.host(target(id, 22)).slot));
    }

    #[tokio::test]
    async fn an_unreachable_server_is_not_dialled_again_at_once() {
        let pool = SshPool::new(PathBuf::from("sockets"));
        let host = pool.host(target(Id::new(), 1));
        for _ in 0..2 {
            let error = host.connect().await.err();
            assert_eq!(error.map(|e| e.code()), Some("SERVER_UNREACHABLE"));
        }
        assert!(host.slot.connection.lock().await.failure.is_some());
    }
}
