use ferrodock_core::{AppError, AppResult};

const MAX_COMMAND_CHARS: usize = 4000;
const MAX_SERVICE_LEN: usize = 100;
const MAX_TIMEOUT_SECONDS: u32 = 86_400;

pub fn command(value: &str) -> AppResult<String> {
    let text = value.trim();
    if text.is_empty() || text.chars().count() > MAX_COMMAND_CHARS || text.contains('\0') {
        return Err(
            AppError::validation("TASK_COMMAND_INVALID").with_param("max", MAX_COMMAND_CHARS)
        );
    }
    Ok(text.to_owned())
}

pub fn timeout(seconds: u32) -> AppResult<u32> {
    if (1..=MAX_TIMEOUT_SECONDS).contains(&seconds) {
        Ok(seconds)
    } else {
        Err(AppError::validation("TASK_TIMEOUT_INVALID").with_param("max", MAX_TIMEOUT_SECONDS))
    }
}

fn is_service_name(name: &str) -> bool {
    name.len() <= MAX_SERVICE_LEN
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

pub fn service(value: Option<&str>, compose: bool) -> AppResult<Option<String>> {
    if !compose {
        return Ok(None);
    }
    value
        .map(str::trim)
        .filter(|name| is_service_name(name))
        .map(|name| Some(name.to_owned()))
        .ok_or_else(|| AppError::validation("TASK_SERVICE_INVALID"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_tasks_need_a_service_name() -> AppResult<()> {
        assert_eq!(service(Some(" web "), true)?.as_deref(), Some("web"));
        assert_eq!(service(Some("web"), false)?, None);
        for refused in [None, Some(""), Some("-web"), Some("web,other"), Some("a=b")] {
            assert!(service(refused, true).is_err(), "{refused:?}");
        }
        Ok(())
    }

    #[test]
    fn commands_and_timeouts_are_bounded() {
        assert!(command("  ").is_err());
        assert!(command("a\0b").is_err());
        assert!(timeout(0).is_err());
        assert!(timeout(MAX_TIMEOUT_SECONDS + 1).is_err());
    }
}
