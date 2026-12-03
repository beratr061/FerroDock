use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use ferrodock_core::{AppError, AppResult};
use ring::rand::SystemRandom;
use ring::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use serde_json::json;
use zeroize::Zeroizing;

const CLOCK_DRIFT_SECONDS: i64 = 60;
const LIFETIME_SECONDS: i64 = 540;

fn key_invalid() -> AppError {
    AppError::validation("GITHUB_APP_KEY_INVALID")
}

fn key_pair(pem: &str) -> AppResult<RsaKeyPair> {
    let body: Zeroizing<String> = Zeroizing::new(
        pem.lines()
            .map(str::trim)
            .filter(|line| !line.starts_with("-----"))
            .collect(),
    );
    let der = Zeroizing::new(
        STANDARD
            .decode(body.as_bytes())
            .map_err(|_| key_invalid())?,
    );
    let parsed = if pem.contains("BEGIN RSA PRIVATE KEY") {
        RsaKeyPair::from_der(&der)
    } else {
        RsaKeyPair::from_pkcs8(&der)
    };
    parsed.map_err(|_| key_invalid())
}

pub(super) fn app_token(app_id: i64, pem: &str, now: i64) -> AppResult<Zeroizing<String>> {
    let key = key_pair(pem)?;
    let claims = json!({
        "iat": now - CLOCK_DRIFT_SECONDS,
        "exp": now + LIFETIME_SECONDS,
        "iss": app_id.to_string(),
    });
    let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256","typ":"JWT"}"#);
    let payload = URL_SAFE_NO_PAD.encode(claims.to_string());
    let message = format!("{header}.{payload}");
    let mut signature = vec![0; key.public().modulus_len()];
    key.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        message.as_bytes(),
        &mut signature,
    )
    .map_err(|_| key_invalid())?;
    Ok(Zeroizing::new(format!(
        "{message}.{}",
        URL_SAFE_NO_PAD.encode(signature)
    )))
}
