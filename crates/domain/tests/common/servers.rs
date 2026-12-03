use std::sync::{Arc, Mutex, PoisonError};

use ferrodock_core::events::{DomainEvent, EventBus};
use ferrodock_core::notice::NoticeKind;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::ServerRepo;
use ferrodock_db::pg::PgStore;
use ferrodock_db::servers::ServerCheck;
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::auth::Principal;
use ferrodock_domain::servers::{
    Fleet, ServerInput, ServerParts, ServerService, ServerStatus, SshKeyInput,
};
use ferrodock_infra::docker::DockerEngine;
use ferrodock_infra::proxy::ProxyRoutes;
use ferrodock_infra::ssh::SshPool;
use sqlx::PgPool;
use zeroize::Zeroizing;

use super::common;

#[derive(Default)]
pub struct Notices(Mutex<Vec<NoticeKind>>);

impl EventBus for Notices {
    fn publish(&self, event: DomainEvent) {
        if let DomainEvent::Notice(notice) = event {
            let mut kinds = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            kinds.push(notice.kind);
        }
    }
}

impl Notices {
    pub fn seen(&self) -> Vec<NoticeKind> {
        let kinds = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kinds.clone()
    }
}

pub struct Panel {
    pub store: Arc<PgStore>,
    pub owner: Principal,
    pub notices: Arc<Notices>,
    pub fleet: Fleet,
    pub servers: ServerService,
}

impl Panel {
    pub async fn new(pool: PgPool) -> AppResult<Self> {
        let store = Arc::new(PgStore::from_pool(pool));
        let owner = common::sign_up_owner(&store).await?;
        let notices = Arc::new(Notices::default());
        let pool = SshPool::new(std::env::temp_dir().join("fd-sockets"));
        let fleet = Fleet::local(DockerEngine::connect_local()?, ProxyRoutes::new(None))
            .with_servers((store.clone(), store.clone()), common::secrets()?, pool);
        let servers = ServerService::new(ServerParts {
            repo: store.clone(),
            secrets: common::secrets()?,
            audit: AuditLog::new(store.clone()),
            fleet: fleet.clone(),
            events: notices.clone(),
            data_dir: std::env::temp_dir(),
        });
        Ok(Self {
            store,
            owner,
            notices,
            fleet,
            servers,
        })
    }

    pub fn actor(&self) -> Actor<'_> {
        acting(&self.owner)
    }

    pub async fn server(&self, name: &str) -> AppResult<Id> {
        let key = self
            .servers
            .add_ssh_key(self.actor(), key(name, None))
            .await?;
        let input = server(name, key.id);
        Ok(self.servers.create(self.actor(), input).await?.id)
    }

    pub async fn make_ready(&self, id: Id) -> AppResult<()> {
        let check = ServerCheck {
            status: ServerStatus::Ready,
            error_code: None,
            host_key: Some("ssh-ed25519 AAAA".to_owned()),
            address: Some("203.0.113.9".to_owned()),
            report: None,
        };
        self.store.record_check(id, check).await
    }
}

pub fn acting(principal: &Principal) -> Actor<'_> {
    Actor {
        principal,
        ip_address: None,
    }
}

pub fn key(name: &str, private_key: Option<&str>) -> SshKeyInput {
    SshKeyInput {
        name: name.to_owned(),
        private_key: private_key.map(|pem| Zeroizing::new(pem.to_owned())),
        passphrase: None,
    }
}

pub fn server(name: &str, ssh_key_id: Id) -> ServerInput {
    ServerInput {
        name: name.to_owned(),
        host: "203.0.113.9".to_owned(),
        port: 22,
        username: "root".to_owned(),
        ssh_key_id,
        proxy_enabled: true,
        terminal_enabled: false,
    }
}

pub fn code<T>(result: AppResult<T>) -> Option<&'static str> {
    result.err().map(|error: AppError| error.code())
}
