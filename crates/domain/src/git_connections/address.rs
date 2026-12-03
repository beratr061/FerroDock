use ferrodock_core::{AppError, AppResult};
use ferrodock_infra::git::{GitTransport, parse_repository_url};

const SAMPLE_REPOSITORY: &str = "owner/name";

fn is_https(url: &str) -> bool {
    parse_repository_url(url).is_ok_and(|transport| transport == GitTransport::Https)
}

pub(super) fn clean_base_url(value: &str) -> AppResult<String> {
    let base = value.trim().trim_end_matches('/');
    if is_https(&format!("{base}/{SAMPLE_REPOSITORY}")) {
        Ok(base.to_owned())
    } else {
        Err(AppError::validation("GIT_CONNECTION_URL_INVALID"))
    }
}

pub(super) fn checked_repository<'a>(base_url: &str, path: &'a str) -> AppResult<&'a str> {
    let plain = !path.starts_with('/') && !path.ends_with('/') && path.contains('/');
    if plain && is_https(&format!("{base_url}/{path}")) {
        Ok(path)
    } else {
        Err(AppError::validation("GIT_REPOSITORY_INVALID"))
    }
}

pub fn repository_at<'a>(base_url: &str, url: &'a str) -> Option<&'a str> {
    let path = url.strip_prefix(base_url)?.strip_prefix('/')?;
    let path = path.strip_suffix(".git").unwrap_or(path);
    path.contains('/').then_some(path)
}

pub fn same_repository(left: &str, right: &str) -> bool {
    left.eq_ignore_ascii_case(right)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_urls_are_https_origins_with_an_optional_path() {
        let clean = |value: &str| clean_base_url(value).ok();
        assert_eq!(
            clean(" https://git.example.com/ ").as_deref(),
            Some("https://git.example.com")
        );
        assert_eq!(
            clean("https://example.com:8443/gitea").as_deref(),
            Some("https://example.com:8443/gitea")
        );
        for refused in [
            "http://git.example.com",
            "https://user@git.example.com",
            "https://git.example.com?x=1",
            "https://",
        ] {
            assert_eq!(clean(refused), None, "{refused}");
        }
    }

    #[test]
    fn repositories_are_read_from_clone_urls() {
        let base = "https://git.example.com";
        assert_eq!(
            repository_at(base, "https://git.example.com/acme/team/web.git"),
            Some("acme/team/web")
        );
        assert_eq!(
            repository_at(base, "https://git.example.com.evil.net/a/b"),
            None
        );
        assert!(checked_repository(base, "acme/web").is_ok());
        for refused in [
            "acme",
            "/acme/web",
            "acme/../web",
            "acme/web?x",
            "acme/web/",
        ] {
            assert!(checked_repository(base, refused).is_err(), "{refused}");
        }
    }
}
