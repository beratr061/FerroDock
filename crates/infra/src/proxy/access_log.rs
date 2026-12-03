use serde::Deserialize;
use time::OffsetDateTime;

const NANOSECONDS_IN_MILLISECOND: u64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessEntry {
    pub at: OffsetDateTime,
    pub method: String,
    pub host: String,
    pub path: String,
    pub status: u16,
    pub duration_ms: u64,
    pub size_bytes: u64,
    pub client: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawEntry<'a> {
    router_name: &'a str,
    #[serde(rename = "StartUTC", with = "time::serde::rfc3339")]
    start: OffsetDateTime,
    request_method: String,
    request_host: String,
    request_path: String,
    downstream_status: u16,
    #[serde(default)]
    downstream_content_size: u64,
    duration: u64,
    #[serde(default)]
    client_host: String,
}

pub fn router_prefix(application_key: &str) -> String {
    format!("fd-{application_key}-")
}

fn without_query(mut path: String) -> String {
    path.truncate(path.find('?').unwrap_or(path.len()));
    path
}

pub fn parse_access(line: &str, router_prefix: &str) -> Option<AccessEntry> {
    if !line.starts_with('{') || !line.contains(router_prefix) {
        return None;
    }
    let raw: RawEntry<'_> = serde_json::from_str(line).ok()?;
    raw.router_name
        .starts_with(router_prefix)
        .then(|| AccessEntry {
            at: raw.start,
            method: raw.request_method,
            host: raw.request_host,
            path: without_query(raw.request_path),
            status: raw.downstream_status,
            duration_ms: raw.duration / NANOSECONDS_IN_MILLISECOND,
            size_bytes: raw.downstream_content_size,
            client: raw.client_host,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE: &str = r#"{"ClientHost":"203.0.113.7","DownstreamContentSize":512,"DownstreamStatus":404,"Duration":2500000,"RequestHost":"app.example.com","RequestMethod":"GET","RequestPath":"/a?token=1","RouterName":"fd-abc-d1@file","StartUTC":"2026-12-14T10:00:00.5Z","level":"info","msg":"","time":"2026-12-14T10:00:00Z"}"#;

    #[test]
    fn only_the_routers_of_the_application_are_read() {
        let entry = parse_access(LINE, &router_prefix("abc"));
        assert_eq!(
            entry.map(|entry| (
                entry.status,
                entry.duration_ms,
                entry.path,
                entry.size_bytes
            )),
            Some((404, 2, "/a".to_owned(), 512))
        );
        assert_eq!(parse_access(LINE, &router_prefix("ab")), None);
        let mention = LINE.replace("/a?token=1", "/fd-xyz-d1");
        assert_eq!(parse_access(&mention, &router_prefix("xyz")), None);
        assert_eq!(parse_access("time=x level=info fd-abc-d1", "fd-abc-"), None);
    }
}
