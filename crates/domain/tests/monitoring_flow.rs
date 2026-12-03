#[path = "common/applications.rs"]
mod applications;
mod common;
#[path = "common/servers.rs"]
mod fixture;

use std::sync::Arc;

use ferrodock_core::notice::NoticeKind;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::MonitoringRepo;
use ferrodock_domain::audit::AuditLog;
use ferrodock_domain::auth::{Principal, Role};
use ferrodock_domain::domains::{
    DomainOptionsInput, DomainService, DomainSettings, NewDomainInput, RequestFilter,
};
use ferrodock_domain::monitoring::{
    MonitoringParts, MonitoringService, MonitoringSettings, Reading, Span, Strain,
};
use ferrodock_domain::servers::Fleet;
use ferrodock_infra::docker::{DockerEngine, application_key};
use ferrodock_infra::proxy::ProxyRoutes;
use fixture::{Panel, acting, code};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

fn service(panel: &Panel) -> MonitoringService {
    MonitoringService::new(MonitoringParts {
        repo: panel.store.clone(),
        servers: panel.store.clone(),
        fleet: panel.fleet.clone(),
        audit: AuditLog::new(panel.store.clone()),
        events: panel.notices.clone(),
        data_dir: std::env::temp_dir(),
    })
}

fn limits(percent: u8) -> MonitoringSettings {
    MonitoringSettings {
        enabled: true,
        cpu_percent: Some(percent),
        memory_percent: None,
        disk_percent: Some(percent),
    }
}

fn reading(taken_at: OffsetDateTime, cpu_percent: f32) -> Reading {
    Reading {
        taken_at,
        cpu_percent,
        memory_used: 50,
        memory_total: 100,
        disk_used: 10,
        disk_total: 100,
        received_per_second: None,
        sent_per_second: Some(7),
    }
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn limits_belong_to_one_server_and_its_owner(pool: PgPool) -> AppResult<()> {
    let panel = Panel::new(pool).await?;
    let monitoring = service(&panel);
    let id = panel.server("web").await?;
    let (actor, owner) = (panel.actor(), &panel.owner);

    monitoring.configure(actor, None, limits(80)).await?;
    monitoring.configure(actor, Some(id), limits(70)).await?;
    monitoring.configure(actor, Some(id), limits(75)).await?;
    let here = monitoring.overview(owner, None, Span::Hour).await?.settings;
    assert_eq!((here.cpu_percent, here.disk_percent), (Some(80), None));
    let there = monitoring.overview(owner, Some(id), Span::Hour).await?;
    assert_eq!(there.settings, limits(75));

    let silly = monitoring.configure(actor, None, limits(20)).await;
    assert_eq!(code(silly), Some("MONITORING_LIMIT_INVALID"));
    let as_role = |role| Principal {
        role,
        ..owner.clone()
    };
    let admin = as_role(Role::Admin);
    let refused = monitoring.configure(acting(&admin), None, limits(80)).await;
    assert_eq!(code(refused), Some("FORBIDDEN"));
    let developer = as_role(Role::Developer);
    assert!(
        monitoring
            .overview(&developer, None, Span::Day)
            .await
            .is_ok()
    );
    let listed = monitoring.container_stats(&developer, None).await;
    assert_eq!(code(listed), Some("FORBIDDEN"));
    let stranger = Principal {
        organization_id: Id::new(),
        ..owner.clone()
    };
    let foreign = monitoring.overview(&stranger, Some(id), Span::Hour).await;
    assert_eq!(code(foreign), Some("SERVER_NOT_FOUND"));
    let foreign = monitoring
        .configure(acting(&stranger), Some(id), limits(80))
        .await;
    assert_eq!(code(foreign), Some("SERVER_NOT_FOUND"));
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn readings_are_averaged_per_server_and_forgotten(pool: PgPool) -> AppResult<()> {
    let panel = Panel::new(pool).await?;
    let monitoring = service(&panel);
    let id = panel.server("web").await?;
    let now = OffsetDateTime::now_utc();
    let five_minutes = Duration::minutes(5).whole_seconds();
    let start = now - Duration::hours(2);
    let start = start - Duration::seconds(start.unix_timestamp() % five_minutes);
    for (minute, cpu) in [(0, 10.0), (4, 30.0), (5, 50.0)] {
        let taken = reading(start + Duration::minutes(minute), cpu);
        panel.store.record_reading(None, taken).await?;
    }
    let old = reading(now - Duration::hours(25), 99.0);
    panel.store.record_reading(Some(id), old).await?;
    panel.make_ready(id).await?;
    let server = panel.servers.owned(&panel.owner, id).await?;
    let busy = Strain {
        kind: NoticeKind::CpuHigh,
        percent: 95,
    };
    let kept = reading(now - Duration::minutes(5), 95.0);
    monitoring.keep(Some(&server), kept, vec![busy]).await?;
    assert_eq!(panel.notices.seen(), [NoticeKind::CpuHigh]);

    let owner = &panel.owner;
    let day = monitoring.overview(owner, None, Span::Day).await?.readings;
    let shown: Vec<(f32, Option<i64>, Option<i64>)> = day
        .iter()
        .map(|reading| {
            (
                reading.cpu_percent,
                reading.received_per_second,
                reading.sent_per_second,
            )
        })
        .collect();
    assert_eq!(shown, [(20.0, None, Some(7)), (50.0, None, Some(7))]);
    let hour = monitoring.overview(owner, None, Span::Hour).await?;
    assert_eq!(hour.readings, []);

    monitoring.forget_old(now).await?;
    let everything = panel
        .store
        .readings(Some(id), now - Duration::days(3), Duration::minutes(1))
        .await?;
    assert_eq!(everything.len(), 1);
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn recording_requests_is_switched_per_application(pool: PgPool) -> AppResult<()> {
    let panel = Panel::new(pool).await?;
    let actor = panel.actor();
    let id = applications::application_in(&panel.store, actor, "Shop").await?;
    let dir = std::env::temp_dir().join(format!("fd-proxy-{}", Id::new()));
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(AppError::internal)?;
    let domains = DomainService::new(
        (panel.store.clone(), panel.store.clone()),
        Fleet::local(
            DockerEngine::connect_local()?,
            ProxyRoutes::new(Some(dir.clone())),
        ),
        DomainSettings::default(),
        AuditLog::new(Arc::clone(&panel.store) as _),
    );
    let input = NewDomainInput {
        host: "shop.example.com".to_owned(),
        path_prefix: None,
        container_port: 8080,
        https: false,
        service: None,
        basic_auth: None,
        options: DomainOptionsInput::default(),
    };
    domains.add(actor, id, input).await?;
    let file = dir.join(format!("app-{}.yml", application_key(id)));
    for wanted in [false, true, false] {
        domains.set_request_log(actor, id, wanted).await?;
        let routes = tokio::fs::read_to_string(&file).await.unwrap_or_default();
        assert!(routes.contains(&format!("\"accessLogs\": {wanted}")));
    }
    let log = domains
        .requests(actor.principal, id, &RequestFilter::default())
        .await?;
    assert!(!log.enabled && log.entries.is_empty());
    let viewer = Principal {
        role: Role::Viewer,
        ..panel.owner.clone()
    };
    let refused = domains.set_request_log(acting(&viewer), id, true).await;
    assert_eq!(code(refused), Some("FORBIDDEN"));
    let hidden = domains
        .requests(&viewer, id, &RequestFilter::default())
        .await;
    assert_eq!(code(hidden), Some("FORBIDDEN"));
    let _ = tokio::fs::remove_dir_all(&dir).await;
    Ok(())
}
