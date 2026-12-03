use std::borrow::Cow;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ferrodock_core::{AppError, AppResult, ErrorKind, Id};
use russh::client::{self, Handle};
use russh::keys::{
    Algorithm, EcdsaCurve, PrivateKeyWithHashAlg, PublicKey, PublicKeyOrCertificate,
};
use russh::{Channel, Preferred};
use tokio::net::TcpStream;
use zeroize::Zeroizing;

use super::keys::{fingerprint, parse_private};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const LOGIN_TIMEOUT: Duration = Duration::from_secs(20);
const KEEPALIVE: Duration = Duration::from_secs(20);
const HOST_KEYS: &[Algorithm] = &[
    Algorithm::Ed25519,
    Algorithm::Ecdsa {
        curve: EcdsaCurve::NistP256,
    },
    Algorithm::Ecdsa {
        curve: EcdsaCurve::NistP384,
    },
    Algorithm::Ecdsa {
        curve: EcdsaCurve::NistP521,
    },
];

#[derive(Clone)]
pub struct SshTarget {
    pub id: Id,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub private_key: Zeroizing<String>,
    pub host_key: Option<String>,
}

impl std::fmt::Debug for SshTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SshTarget")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl PartialEq for SshTarget {
    fn eq(&self, other: &Self) -> bool {
        (self.id, &self.host, self.port, &self.username)
            == (other.id, &other.host, other.port, &other.username)
            && self.private_key == other.private_key
            && self.host_key == other.host_key
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostFacts {
    pub host_key: String,
    pub fingerprint: String,
    pub address: IpAddr,
}

#[derive(Clone)]
pub(super) struct HostKeyCheck {
    pinned: Option<PublicKey>,
    seen: Arc<Mutex<Option<PublicKey>>>,
}

impl HostKeyCheck {
    fn new(pinned: Option<PublicKey>) -> Self {
        Self {
            pinned,
            seen: Arc::default(),
        }
    }

    fn seen(&self) -> Option<PublicKey> {
        let seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.clone()
    }

    fn accepts(&self, offered: &PublicKey) -> bool {
        self.pinned
            .as_ref()
            .is_none_or(|pinned| pinned.key_data() == offered.key_data())
    }
}

impl client::Handler for HostKeyCheck {
    type Error = russh::Error;

    fn check_server_key(
        &mut self,
        offered: &PublicKeyOrCertificate,
    ) -> impl Future<Output = Result<bool, Self::Error>> {
        let key = offered.public_key();
        let accepted = self.accepts(&key);
        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(key);
        std::future::ready(Ok(accepted))
    }
}

pub(super) struct Session {
    handle: Handle<HostKeyCheck>,
    pub facts: HostFacts,
}

pub(super) fn unreachable(source: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> AppError {
    AppError::new(ErrorKind::Unavailable, "SERVER_UNREACHABLE").with_source(source)
}

fn config(pinned: Option<&PublicKey>) -> Arc<client::Config> {
    let key = pinned.map_or(Cow::Borrowed(HOST_KEYS), |key| {
        Cow::Owned(vec![key.algorithm()])
    });
    Arc::new(client::Config {
        keepalive_interval: Some(KEEPALIVE),
        nodelay: true,
        preferred: Preferred {
            key,
            ..Preferred::default()
        },
        ..client::Config::default()
    })
}

fn login_error(check: &HostKeyCheck, error: russh::Error) -> AppError {
    let refused = check.seen().is_some_and(|seen| !check.accepts(&seen));
    let unoffered = check.pinned.is_some() && matches!(error, russh::Error::NoCommonAlgo { .. });
    if refused || unoffered {
        AppError::conflict("SERVER_HOST_KEY_CHANGED")
    } else {
        unreachable(error)
    }
}

async fn log_in(
    target: &SshTarget,
    socket: TcpStream,
) -> AppResult<(Handle<HostKeyCheck>, PublicKey)> {
    let pinned = target
        .host_key
        .as_deref()
        .map(PublicKey::from_openssh)
        .transpose()
        .map_err(AppError::internal)?;
    let check = HostKeyCheck::new(pinned);
    let mut handle = client::connect_stream(config(check.pinned.as_ref()), socket, check.clone())
        .await
        .map_err(|error| login_error(&check, error))?;
    let key = PrivateKeyWithHashAlg::new(Arc::new(parse_private(&target.private_key)?), None);
    let login = handle
        .authenticate_publickey(target.username.as_str(), key)
        .await
        .map_err(unreachable)?;
    if !login.success() {
        return Err(AppError::validation("SERVER_LOGIN_REFUSED"));
    }
    let host_key = check
        .seen()
        .ok_or_else(|| AppError::new(ErrorKind::Unavailable, "SERVER_UNREACHABLE"))?;
    Ok((handle, host_key))
}

impl Session {
    pub async fn connect(target: &SshTarget) -> AppResult<Self> {
        let address = (target.host.as_str(), target.port);
        let socket = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(address))
            .await
            .map_err(unreachable)?
            .map_err(unreachable)?;
        let peer = socket.peer_addr().map_err(unreachable)?;
        let (handle, host_key) = tokio::time::timeout(LOGIN_TIMEOUT, log_in(target, socket))
            .await
            .map_err(unreachable)??;
        Ok(Self {
            handle,
            facts: HostFacts {
                fingerprint: fingerprint(&host_key),
                host_key: host_key.to_openssh().map_err(AppError::internal)?,
                address: peer.ip().to_canonical(),
            },
        })
    }

    pub fn is_open(&self) -> bool {
        !self.handle.is_closed()
    }

    pub async fn open_channel(&self) -> AppResult<Channel<client::Msg>> {
        self.handle
            .channel_open_session()
            .await
            .map_err(unreachable)
    }

    pub async fn open_socket(&self, path: &str) -> AppResult<Channel<client::Msg>> {
        self.handle
            .channel_open_direct_streamlocal(path)
            .await
            .map_err(|error| {
                AppError::new(ErrorKind::Unavailable, "SERVER_DOCKER_REFUSED").with_source(error)
            })
    }
}
