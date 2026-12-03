use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use ferrodock_core::crypto::{hex, random_bytes, random_text};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::json;
use sha2::Sha256;
use time::{Duration, OffsetDateTime};

const PREFIX: &str = "SERVICE_";
const ADDRESS_KINDS: [&str; 2] = ["URL_", "FQDN_"];
const JWT_SECRET: &str = "SERVICE_PASSWORD_JWT";
const SIGNED_TOKENS: [(&str, &str); 2] = [
    ("SERVICE_SUPABASEANON_KEY", "anon"),
    ("SERVICE_SUPABASESERVICE_KEY", "service_role"),
];
const SYMBOLS: [&str; 4] = ["!", "%", "*", "-"];
const TOKEN_YEARS: i64 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressKey {
    pub name: String,
    pub port: Option<u16>,
    pub url: bool,
}

pub fn address_key(key: &str) -> Option<AddressKey> {
    let rest = key.strip_prefix(PREFIX)?;
    let name = ADDRESS_KINDS
        .iter()
        .find_map(|kind| rest.strip_prefix(kind))?;
    let port = name
        .rsplit_once('_')
        .and_then(|(name, port)| Some((name, port.parse::<u16>().ok()?)));
    let (name, port) = port.map_or((name, None), |(name, port)| (name, Some(port)));
    (!name.is_empty()).then(|| AddressKey {
        name: name.to_owned(),
        port,
        url: rest.starts_with(ADDRESS_KINDS[0]),
    })
}

fn sized_bytes(length: usize) -> Vec<u8> {
    random_bytes::<128>()[..length.min(128)].to_vec()
}

fn with_symbols(length: usize) -> String {
    let picks = random_bytes::<4>();
    let symbols: String = picks
        .iter()
        .map(|pick| SYMBOLS[usize::from(pick % 4)])
        .collect();
    format!("{}{symbols}", random_text(length - symbols.len()))
}

pub fn random_value(key: &str) -> Option<String> {
    let (kind, name) = key.strip_prefix(PREFIX)?.split_once('_')?;
    let size = name
        .split('_')
        .next()
        .and_then(|size| size.parse::<usize>().ok())
        .filter(|size| matches!(size, 32 | 64 | 128));
    match kind {
        "PASSWORD" | "BASE64" => Some(random_text(size.unwrap_or(32))),
        "PASSWORDWITHSYMBOLS" => Some(with_symbols(size.unwrap_or(32))),
        "REALBASE64" => Some(STANDARD.encode(sized_bytes(size.unwrap_or(32)))),
        "HEX" => Some(hex(&sized_bytes(size.unwrap_or(32) / 2))),
        "USER" => Some(random_text(16)),
        "LOWERCASEUSER" => Some(random_text(16).to_lowercase()),
        _ => None,
    }
}

fn signed_token(secret: &str, role: &str) -> Option<String> {
    let now = OffsetDateTime::now_utc();
    let claims = json!({
        "iss": "supabase",
        "role": role,
        "iat": now.unix_timestamp(),
        "exp": (now + Duration::days(365 * TOKEN_YEARS)).unix_timestamp(),
    });
    let header = json!({ "alg": "HS256", "typ": "JWT" });
    let [header, claims] =
        [header, claims].map(|part| URL_SAFE_NO_PAD.encode(part.to_string().as_bytes()));
    let signed = format!("{header}.{claims}");
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).ok()?;
    mac.update(signed.as_bytes());
    let signature = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Some(format!("{signed}.{signature}"))
}

pub fn missing_secrets<'a>(
    keys: impl Iterator<Item = &'a str>,
    current: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let wanted: Vec<&str> = keys.filter(|key| !current.contains_key(*key)).collect();
    let mut created: BTreeMap<String, String> = wanted
        .iter()
        .filter_map(|key| Some(((*key).to_owned(), random_value(key)?)))
        .collect();
    for (key, role) in SIGNED_TOKENS {
        let secret = current.get(JWT_SECRET).or_else(|| created.get(JWT_SECRET));
        let token = secret
            .filter(|_| wanted.contains(&key))
            .and_then(|secret| signed_token(secret, role));
        if let Some(token) = token {
            created.insert(key.to_owned(), token);
        }
    }
    created
}

pub fn is_generated(key: &str) -> bool {
    random_value(key).is_some() || SIGNED_TOKENS.iter().any(|(token, _)| *token == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_keys_carry_a_name_and_maybe_a_port() {
        let key = address_key("SERVICE_URL_MY_APP_3000");
        let expected = AddressKey {
            name: "MY_APP".to_owned(),
            port: Some(3000),
            url: true,
        };
        assert_eq!(key, Some(expected));
        let host = address_key("SERVICE_FQDN_GHOST");
        assert_eq!(host.map(|key| (key.port, key.url)), Some((None, false)));
        assert_eq!(address_key("SERVICE_PASSWORD_DB"), None);
    }

    #[test]
    fn generated_values_have_the_requested_shape() {
        let length = |key: &str| random_value(key).map(|value| value.len());
        assert_eq!(length("SERVICE_PASSWORD_DB"), Some(32));
        assert_eq!(length("SERVICE_PASSWORD_64_DB"), Some(64));
        assert_eq!(length("SERVICE_PASSWORDWITHSYMBOLS_DB"), Some(32));
        assert_eq!(length("SERVICE_HEX_64_DB"), Some(64));
        assert_eq!(length("SERVICE_REALBASE64_32_DB"), Some(44));
        assert_eq!(length("SERVICE_USER_DB"), Some(16));
        assert_eq!(length("SERVICE_UNKNOWN_DB"), None);
        assert_eq!(length("DATABASE_URL"), None);
    }

    #[test]
    fn stored_secrets_are_kept_and_tokens_are_signed_with_them() {
        let current = BTreeMap::from([(JWT_SECRET.to_owned(), "stored".to_owned())]);
        let keys = [JWT_SECRET, "SERVICE_SUPABASEANON_KEY", "SERVICE_USER_DB"];
        let created = missing_secrets(keys.into_iter(), &current);
        let names: Vec<&str> = created.keys().map(String::as_str).collect();
        assert_eq!(names, ["SERVICE_SUPABASEANON_KEY", "SERVICE_USER_DB"]);
        assert_eq!(created[names[0]].split('.').count(), 3);
    }
}
