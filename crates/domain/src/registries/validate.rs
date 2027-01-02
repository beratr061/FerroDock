use ferrodock_core::{AppError, AppResult};
use ferrodock_infra::docker::registry_host;
use zeroize::Zeroizing;

const MAX_HOST_LEN: usize = 260;
const MAX_USERNAME_LEN: usize = 255;
const MAX_PASSWORD_LEN: usize = 16_384;

pub(super) fn host(address: &str) -> AppResult<String> {
    registry_host(address)
        .filter(|host| host.len() <= MAX_HOST_LEN)
        .ok_or_else(|| AppError::validation("REGISTRY_HOST_INVALID"))
}

pub(super) fn username(value: &str) -> AppResult<String> {
    let trimmed = value.trim();
    let valid = !trimmed.is_empty()
        && trimmed.chars().count() <= MAX_USERNAME_LEN
        && !trimmed.chars().any(|c| c.is_control() || c == ':');
    if valid {
        Ok(trimmed.to_owned())
    } else {
        Err(AppError::validation("REGISTRY_USERNAME_INVALID"))
    }
}

pub(super) fn password(value: &str) -> AppResult<Zeroizing<String>> {
    let trimmed = value.trim_end_matches(['\r', '\n']);
    let valid = !trimmed.is_empty() && trimmed.len() <= MAX_PASSWORD_LEN && !trimmed.contains('\0');
    if valid {
        Ok(Zeroizing::new(trimmed.to_owned()))
    } else {
        Err(AppError::validation("REGISTRY_PASSWORD_INVALID"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_case_and_key_files_but_refuses_ambiguous_names() {
        assert_eq!(username(" AWS ").ok().as_deref(), Some("AWS"));
        assert!(username("_json_key").is_ok());
        assert!(username("a:b").is_err() && username("  ").is_err());
        let key_file = "{\n  \"type\": \"service_account\"\n}\n";
        let kept = password(key_file).ok();
        assert_eq!(
            kept.as_ref().map(|kept| kept.as_str()),
            Some(key_file.trim_end())
        );
        assert!(password("\n").is_err() && password("a\0b").is_err());
    }
}
