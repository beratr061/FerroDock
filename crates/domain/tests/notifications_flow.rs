mod common;

use std::sync::Arc;
use std::time::Duration;

use ferrodock_core::notice::{Notice, NoticeKind};
use ferrodock_core::{AppError, AppResult};
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::{Actor, AuditLog};
use ferrodock_domain::auth::{Principal, Role};
use ferrodock_domain::notifications::{
    ChannelInput, ChannelSettings, Language, NotificationService,
};
use ferrodock_infra::notify::Notifier;
use sqlx::PgPool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use zeroize::Zeroizing;

fn service(store: &Arc<PgStore>) -> AppResult<NotificationService> {
    Ok(NotificationService::new(
        store.clone(),
        common::secrets()?,
        Notifier::new("ferrodock-test")?,
        AuditLog::new(store.clone()),
    ))
}

fn input(settings: ChannelSettings, secret: Option<&str>) -> ChannelInput {
    ChannelInput {
        name: "ops".to_owned(),
        settings,
        secret: secret.map(|secret| Zeroizing::new(secret.to_owned())),
        events: vec![NoticeKind::DeploymentFailed, NoticeKind::CrashLoop],
        language: Language::Tr,
        enabled: true,
    }
}

fn gotify(server: &str) -> ChannelSettings {
    ChannelSettings::Gotify {
        server: server.to_owned(),
    }
}

fn code<T>(result: AppResult<T>) -> Option<&'static str> {
    result.err().map(|error| error.code())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn stored_tokens_never_follow_a_channel_to_another_server(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let service = service(&store)?;
    let first = input(gotify("https://push.example.com"), None);
    assert_eq!(
        code(service.create(actor, first).await),
        Some("NOTIFICATION_SECRET_REQUIRED")
    );
    let created = service
        .create(
            actor,
            input(gotify("https://push.example.com"), Some("app-token")),
        )
        .await?;
    assert!(created.has_secret);
    let renamed = ChannelInput {
        name: "oncall".to_owned(),
        ..input(gotify("https://push.example.com"), None)
    };
    assert!(service.update(actor, created.id, renamed).await?.has_secret);
    let moved = input(gotify("https://evil.example.com"), None);
    assert_eq!(
        code(service.update(actor, created.id, moved).await),
        Some("NOTIFICATION_SECRET_REQUIRED")
    );
    let developer = Principal {
        role: Role::Developer,
        ..owner.clone()
    };
    assert_eq!(code(service.list(&developer).await), Some("FORBIDDEN"));
    service.delete(actor, created.id).await?;
    assert!(service.list(&owner).await?.is_empty());
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn only_subscribed_events_are_sent_and_repeats_are_throttled(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let service = service(&store)?;
    let notice = |kind| Notice::new(kind, Some(owner.organization_id), "web");
    let crash =
        || notice(NoticeKind::CrashLoop).at_most_every(Duration::from_secs(3600), "container-1");
    assert!(service.recipients(&crash()).await?.is_empty());
    let settings = ChannelSettings::Webhook {
        url: "http://127.0.0.1:1/".to_owned(),
    };
    service.create(actor, input(settings, None)).await?;
    assert_eq!(service.recipients(&crash()).await?.len(), 1);
    assert!(service.recipients(&crash()).await?.is_empty());
    let other = notice(NoticeKind::CrashLoop).at_most_every(Duration::from_secs(1), "container-2");
    assert_eq!(service.recipients(&other).await?.len(), 1);
    let succeeded = notice(NoticeKind::DeploymentSucceeded);
    assert!(service.recipients(&succeeded).await?.is_empty());
    let elsewhere = Notice {
        organization_id: Some(ferrodock_core::Id::new()),
        ..notice(NoticeKind::DeploymentFailed)
    };
    assert!(service.recipients(&elsewhere).await?.is_empty());
    Ok(())
}

async fn receive_once(listener: TcpListener) -> std::io::Result<String> {
    let (mut stream, _) = listener.accept().await?;
    let mut buffer = vec![0; 8192];
    let mut received = String::new();
    while !received.ends_with('}') {
        let length = stream.read(&mut buffer).await?;
        received.push_str(&String::from_utf8_lossy(&buffer[..length]));
    }
    stream
        .write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
        .await?;
    Ok(received)
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn the_dispatcher_delivers_and_records_the_result(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let service = service(&store)?.with_public_url(Some("https://panel.test".to_owned()));
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(AppError::internal)?;
    let address = listener.local_addr().map_err(AppError::internal)?;
    let settings = ChannelSettings::Webhook {
        url: format!("http://{address}/hook"),
    };
    let created = service.create(actor, input(settings, None)).await?;
    let (sender, receiver) = mpsc::channel(4);
    let receiving = tokio::spawn(receive_once(listener));
    tokio::spawn(service.clone().dispatch(receiver));
    let notice = Notice::new(
        NoticeKind::DeploymentFailed,
        Some(owner.organization_id),
        "web",
    )
    .link("/applications/1");
    sender.send(notice).await.map_err(AppError::internal)?;
    let request = receiving
        .await
        .map_err(AppError::internal)?
        .map_err(AppError::internal)?;
    assert!(request.contains("Dağıtım başarısız: web"));
    assert!(request.contains("https://panel.test/applications/1"));
    for _ in 0..50 {
        let listed = service.list(&owner).await?;
        if listed.iter().any(|channel| channel.last_sent_at.is_some()) {
            return service.delete(actor, created.id).await;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Err(AppError::internal("the delivery was not recorded"))
}
