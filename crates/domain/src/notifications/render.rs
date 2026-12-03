use ferrodock_core::notice::{Notice, NoticeField, NoticeKind};
use ferrodock_infra::notify::Message;
use serde_json::{Map, Value, json};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::model::Language;

fn heading(kind: NoticeKind, language: Language) -> &'static str {
    let (en, tr) = match kind {
        NoticeKind::DeploymentSucceeded => ("Deployment succeeded", "Dağıtım başarılı"),
        NoticeKind::DeploymentFailed => ("Deployment failed", "Dağıtım başarısız"),
        NoticeKind::BackupSucceeded => ("Backup succeeded", "Yedek alındı"),
        NoticeKind::BackupFailed => ("Backup failed", "Yedek alınamadı"),
        NoticeKind::BackupMissed => ("Backup is overdue", "Yedek gecikti"),
        NoticeKind::TaskSucceeded => ("Scheduled task succeeded", "Zamanlanmış görev başarılı"),
        NoticeKind::TaskFailed => ("Scheduled task failed", "Zamanlanmış görev başarısız"),
        NoticeKind::CrashLoop => (
            "Container keeps restarting",
            "Container sürekli yeniden başlıyor",
        ),
        NoticeKind::CpuHigh => ("Processor is busy", "İşlemci çok meşgul"),
        NoticeKind::MemoryHigh => ("Memory is running out", "Bellek azalıyor"),
        NoticeKind::DiskHigh => ("Disk is filling up", "Disk doluyor"),
        NoticeKind::CleanupFinished => ("Docker cleanup finished", "Docker temizliği bitti"),
        NoticeKind::ServerUnreachable => ("Server unreachable", "Sunucuya ulaşılamıyor"),
        NoticeKind::UpdateAvailable => ("Panel update available", "Panel güncellemesi var"),
    };
    pick(language, en, tr)
}

fn label(field: NoticeField, language: Language) -> &'static str {
    let (en, tr) = match field {
        NoticeField::Commit => ("Commit", "Commit"),
        NoticeField::Destination => ("Destination", "Hedef"),
        NoticeField::ExitCode => ("Exit code", "Çıkış kodu"),
        NoticeField::LastSuccess => ("Last success", "Son başarılı"),
        NoticeField::Reclaimed => ("Space freed", "Açılan alan"),
        NoticeField::Restarts => ("Restarts", "Yeniden başlama"),
        NoticeField::Size => ("Size", "Boyut"),
        NoticeField::Usage => ("Usage", "Kullanım"),
        NoticeField::Version => ("Version", "Sürüm"),
    };
    pick(language, en, tr)
}

fn pick(language: Language, en: &'static str, tr: &'static str) -> &'static str {
    match language {
        Language::En => en,
        Language::Tr => tr,
    }
}

fn payload(notice: &Notice, title: &str, link: Option<&str>) -> Value {
    let details: Map<String, Value> = notice
        .details
        .iter()
        .filter_map(|(field, value)| {
            let key = serde_json::to_value(field).ok()?;
            Some((key.as_str()?.to_owned(), json!(value)))
        })
        .collect();
    json!({
        "event": notice.kind,
        "text": title,
        "subject": notice.subject,
        "error_code": notice.error_code,
        "details": details,
        "url": link,
        "sent_at": OffsetDateTime::now_utc().format(&Rfc3339).ok(),
    })
}

pub(super) fn message(notice: &Notice, language: Language, public_url: Option<&str>) -> Message {
    let heading = heading(notice.kind, language);
    let title = if notice.subject.is_empty() {
        heading.to_owned()
    } else {
        format!("{heading}: {}", notice.subject)
    };
    let error = notice
        .error_code
        .iter()
        .map(|code| format!("{}: {code}", pick(language, "Error", "Hata")));
    let details = notice
        .details
        .iter()
        .map(|(field, value)| format!("{}: {value}", label(*field, language)));
    let body: Vec<String> = error.chain(details).collect();
    let link = public_url
        .zip(notice.path.as_deref())
        .map(|(origin, path)| format!("{}{path}", origin.trim_end_matches('/')));
    Message {
        body: body.join("\n"),
        urgent: notice.kind.is_urgent(),
        payload: payload(notice, &title, link.as_deref()),
        title,
        link,
    }
}

pub(super) fn test_message(language: Language, panel: Option<&str>) -> Message {
    let title = pick(
        language,
        "FerroDock test notification",
        "FerroDock deneme bildirimi",
    );
    Message {
        title: title.to_owned(),
        body: pick(
            language,
            "This channel is set up correctly.",
            "Bu kanal doğru ayarlanmış.",
        )
        .to_owned(),
        link: panel.map(str::to_owned),
        urgent: false,
        payload: json!({ "event": "test", "text": title }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_both_languages_with_a_panel_link() {
        let notice = Notice::new(NoticeKind::BackupFailed, None, "shop-db")
            .error(Some("BACKUP_DUMP_FAILED".to_owned()))
            .detail(NoticeField::Destination, "s3")
            .link("/databases/1");
        let turkish = message(&notice, Language::Tr, Some("https://panel.test/"));
        assert_eq!(turkish.title, "Yedek alınamadı: shop-db");
        assert_eq!(turkish.body, "Hata: BACKUP_DUMP_FAILED\nHedef: s3");
        assert_eq!(
            turkish.link.as_deref(),
            Some("https://panel.test/databases/1")
        );
        assert_eq!(turkish.payload["details"]["destination"], "s3");
        let english = message(&notice, Language::En, None);
        assert_eq!(english.title, "Backup failed: shop-db");
        assert!(english.link.is_none() && english.urgent);
    }
}
