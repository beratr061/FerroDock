use ferrodock_core::{AppError, AppResult, Id};
use zeroize::Zeroizing;

const MAX_HOST_LEN: usize = 253;
const MAX_USERNAME_LEN: usize = 32;

#[derive(Debug)]
pub struct ServerInput {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub ssh_key_id: Id,
    pub proxy_enabled: bool,
    pub terminal_enabled: bool,
}

#[derive(Debug)]
pub struct SshKeyInput {
    pub name: String,
    pub private_key: Option<Zeroizing<String>>,
    pub passphrase: Option<Zeroizing<String>>,
}

pub(super) fn host(value: &str) -> AppResult<String> {
    let value = value.trim().trim_matches(['[', ']']);
    let address = value.parse::<std::net::IpAddr>().is_ok();
    let named = value.len() <= MAX_HOST_LEN
        && value.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        });
    if address || named {
        Ok(value.to_ascii_lowercase())
    } else {
        Err(AppError::validation("SERVER_HOST_INVALID"))
    }
}

pub(super) fn port(value: u16) -> AppResult<u16> {
    if value == 0 {
        Err(AppError::validation("SERVER_PORT_INVALID"))
    } else {
        Ok(value)
    }
}

pub(super) fn username(value: &str) -> AppResult<String> {
    let value = value.trim();
    let mut bytes = value.bytes();
    let starts_well = bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_lowercase() || byte == b'_');
    let continues_well =
        bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
    if starts_well && continues_well && value.len() <= MAX_USERNAME_LEN {
        Ok(value.to_owned())
    } else {
        Err(AppError::validation("SERVER_USERNAME_INVALID"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_are_addresses_or_names() {
        assert_eq!(host(" [2001:db8::1] ").ok().as_deref(), Some("2001:db8::1"));
        assert_eq!(
            host("Build-1.Example.com").ok().as_deref(),
            Some("build-1.example.com")
        );
        for bad in ["", "a b", "-x.com", "a..b", "host:22", "user@host"] {
            assert!(host(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn usernames_follow_the_system_rules() {
        assert_eq!(username("deploy").ok().as_deref(), Some("deploy"));
        for bad in ["", "1st", "a b", "x;reboot", "-u"] {
            assert!(username(bad).is_err(), "{bad}");
        }
    }
}
