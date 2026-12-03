use ferrodock_core::{AppError, AppResult};

const PROXY_SETTINGS: &str = include_str!("scripts/traefik.yml");

pub(super) fn proxy_settings(acme_email: Option<&str>) -> String {
    let kept = PROXY_SETTINGS.lines().filter_map(|line| {
        if line.contains("__ACME_EMAIL__") {
            acme_email.map(|email| line.replace("__ACME_EMAIL__", email))
        } else {
            Some(line.to_owned())
        }
    });
    kept.fold(String::new(), |text, line| text + &line + "\n")
}

pub(super) fn acme_email(value: Option<&str>) -> AppResult<Option<String>> {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let shaped = value.split_once('@').is_some_and(|(name, domain)| {
        !name.is_empty() && domain.contains('.') && !domain.contains('@')
    });
    let plain = value
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"@.+-_".contains(&byte));
    if shaped && plain && value.len() <= 254 {
        Ok(Some(value.to_owned()))
    } else {
        Err(AppError::validation("ACME_EMAIL_INVALID"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_proxies_use_the_settings_of_the_panel() -> std::io::Result<()> {
        let root = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../deploy/traefik/traefik.yml"
        );
        let deployed = std::fs::read_to_string(root)?.replace("\r\n", "\n");
        assert_eq!(deployed, PROXY_SETTINGS.replace("\r\n", "\n"));
        Ok(())
    }

    #[test]
    fn the_contact_address_is_optional_but_must_be_plain() {
        assert!(proxy_settings(Some("a@b.co")).contains("      email: a@b.co\n"));
        assert!(!proxy_settings(None).contains("email"));
        assert_eq!(acme_email(Some(" ")).ok(), Some(None));
        for bad in ["a@b", "a b@c.co", "a@b.co\nstorage: /x", "@b.co"] {
            assert!(acme_email(Some(bad)).is_err(), "{bad}");
        }
    }
}
