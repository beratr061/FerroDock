use fast_glob::{glob_match, validate};
use ferrodock_core::{AppError, AppResult};

const MAX_PATTERNS: usize = 50;
const MAX_PATTERN_CHARS: usize = 200;

fn split_negation(pattern: &str) -> (bool, &str) {
    pattern
        .strip_prefix('!')
        .map_or((true, pattern), |rest| (false, rest))
}

fn covers(pattern: &str, path: &str) -> bool {
    let pattern = pattern.trim_end_matches('/');
    glob_match(pattern, path) || glob_match(format!("{pattern}/**"), path)
}

pub fn clean_patterns(lines: &[String]) -> AppResult<Vec<String>> {
    let patterns: Vec<String> = lines
        .iter()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect();
    if patterns.len() > MAX_PATTERNS {
        return Err(AppError::validation("WATCH_PATHS_TOO_MANY").with_param("max", MAX_PATTERNS));
    }
    for pattern in &patterns {
        let (_, glob) = split_negation(pattern);
        let usable = !glob.trim_matches('/').is_empty()
            && !glob.starts_with(['/', '!'])
            && pattern.chars().count() <= MAX_PATTERN_CHARS
            && !pattern.chars().any(char::is_control)
            && validate(glob).is_ok();
        if !usable {
            return Err(
                AppError::validation("WATCH_PATH_INVALID").with_param("path", pattern.as_str())
            );
        }
    }
    Ok(patterns)
}

fn is_watched(patterns: &[String], path: &str) -> bool {
    let only_exclusions = patterns.iter().all(|pattern| pattern.starts_with('!'));
    patterns
        .iter()
        .map(|pattern| split_negation(pattern))
        .rfind(|(_, glob)| covers(glob, path))
        .map_or(only_exclusions, |(included, _)| included)
}

pub fn should_deploy(patterns: &[String], changed: Option<&[String]>) -> bool {
    let Some(changed) = changed else { return true };
    patterns.is_empty() || changed.iter().any(|path| is_watched(patterns, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    fn deploys(patterns: &[&str], changed: &[&str]) -> bool {
        should_deploy(&list(patterns), Some(&list(changed)))
    }

    #[test]
    fn matches_globs_and_whole_folders() {
        assert!(deploys(&["apps/web"], &["apps/web/src/main.ts"]));
        assert!(deploys(&["apps/web/"], &["apps/web/package.json"]));
        assert!(!deploys(&["apps/web"], &["apps/website/index.html"]));
        assert!(deploys(&["**/*.rs"], &["README.md", "crates/a/lib.rs"]));
        assert!(!deploys(&["*.rs"], &["crates/a/lib.rs"]));
    }

    #[test]
    fn last_match_wins_and_lone_exclusions_keep_the_rest() {
        let mixed = ["src/**", "!src/docs/**", "src/docs/keep.md"];
        assert!(!deploys(&mixed, &["src/docs/a.md"]));
        assert!(deploys(&mixed, &["src/docs/keep.md"]));
        assert!(deploys(&["!docs"], &["src/main.rs"]));
        assert!(!deploys(&["!docs"], &["docs/a.md"]));
    }

    #[test]
    fn unknown_changes_and_empty_rules_always_deploy() {
        assert!(should_deploy(&list(&["src/**"]), None));
        assert!(should_deploy(&[], Some(&list(&["anything"]))));
        assert!(!should_deploy(&list(&["src/**"]), Some(&[])));
    }

    #[test]
    fn refuses_unusable_patterns() {
        for pattern in ["/etc", "src/{a,b", "!", "!!a", "/"] {
            assert!(clean_patterns(&list(&[pattern])).is_err(), "{pattern}");
        }
        let kept = clean_patterns(&list(&[" src ", "", "!docs"]));
        assert_eq!(kept.ok(), Some(list(&["src", "!docs"])));
    }
}
