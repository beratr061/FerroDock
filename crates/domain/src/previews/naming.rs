use ferrodock_core::{AppError, AppResult};
use ferrodock_infra::proxy::normalize_host;

use crate::text::MAX_NAME_LEN;

const NUMBER: &str = "{{pr}}";
const APPLICATION: &str = "{{app}}";
const SAMPLE_NUMBER: i64 = 123_456;
const MAX_SLUG_PREFIX: usize = 30;

pub(super) fn host(pattern: &str, slug: &str, number: i64) -> String {
    pattern
        .replace(NUMBER, &number.to_string())
        .replace(APPLICATION, slug)
}

pub(super) fn clean_pattern(pattern: &str, slug: &str) -> AppResult<String> {
    let pattern = pattern.trim().to_ascii_lowercase();
    if !pattern.contains(NUMBER) || normalize_host(&host(&pattern, slug, SAMPLE_NUMBER)).is_err() {
        return Err(AppError::validation("PREVIEW_HOST_INVALID"));
    }
    Ok(pattern)
}

pub(super) fn preview_slug(slug: &str, number: i64) -> String {
    let short: String = slug.chars().take(MAX_SLUG_PREFIX).collect();
    format!("{}-pr-{number}", short.trim_end_matches('-'))
}

pub(super) fn preview_name(name: &str, number: i64) -> String {
    let suffix = format!(" #{number}");
    let room = MAX_NAME_LEN.saturating_sub(suffix.len());
    let short: String = name.chars().take(room).collect();
    format!("{short}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_need_the_pull_request_number() {
        let clean = |pattern| clean_pattern(pattern, "web").ok();
        assert_eq!(
            clean(" {{app}}-{{PR}}.Example.com ").as_deref(),
            Some("{{app}}-{{pr}}.example.com")
        );
        assert_eq!(clean("preview.example.com"), None);
        assert_eq!(clean("{{pr}}.example.com/x"), None);
        assert_eq!(clean("{{branch}}-{{pr}}.example.com"), None);
        assert_eq!(
            host("{{app}}-{{pr}}.example.com", "web", 12),
            "web-12.example.com"
        );
    }

    #[test]
    fn names_stay_within_limits() {
        assert_eq!(preview_slug("web", 7), "web-pr-7");
        assert!(preview_slug(&"a".repeat(48), 7).len() <= 48);
        assert_eq!(preview_name("Web", 7), "Web #7");
        assert_eq!(
            preview_name(&"a".repeat(100), 7).chars().count(),
            MAX_NAME_LEN
        );
    }
}
