use ferrodock_core::crypto::random_bytes;
use ferrodock_core::{AppError, AppResult};
use qrcodegen::{QrCode, QrCodeEcc};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use totp_rs::{Builder, Totp};
use zeroize::Zeroizing;

pub const SECRET_BYTES: usize = 20;
pub const RECOVERY_CODES: usize = 10;
const ISSUER: &str = "FerroDock";
const CODE_ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
const CODE_HALF: usize = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecondFactor {
    Totp(String),
    Recovery(String),
}

pub fn new_secret() -> Zeroizing<Vec<u8>> {
    Zeroizing::new(random_bytes::<SECRET_BYTES>().to_vec())
}

pub fn authenticator(secret: &[u8], account: &str) -> AppResult<Totp> {
    Builder::new()
        .with_secret(secret.to_vec())
        .with_account_name(account.replace(':', ""))
        .with_issuer(Some(ISSUER))
        .build()
        .map_err(|_| AppError::internal("TOTP_SECRET_INVALID"))
}

pub fn matching_step(totp: &Totp, code: &str, now: OffsetDateTime) -> Option<i64> {
    let seconds = u64::try_from(now.unix_timestamp()).ok()?;
    totp.check(code, seconds)
        .and_then(|step| i64::try_from(step).ok())
}

pub fn parse_factor(input: &str) -> Option<SecondFactor> {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_ascii_lowercase();
    if cleaned.len() == 6 && cleaned.chars().all(|c| c.is_ascii_digit()) {
        return Some(SecondFactor::Totp(cleaned));
    }
    let valid =
        cleaned.len() == CODE_HALF * 2 && cleaned.bytes().all(|b| CODE_ALPHABET.contains(&b));
    valid.then_some(SecondFactor::Recovery(cleaned))
}

pub fn recovery_hash(normalized: &str) -> Vec<u8> {
    Sha256::digest(normalized.as_bytes()).to_vec()
}

fn recovery_code() -> String {
    let limit = u8::try_from(CODE_ALPHABET.len() * 8).unwrap_or(u8::MAX);
    let mut code = String::with_capacity(CODE_HALF * 2 + 1);
    while code.len() < CODE_HALF * 2 + 1 {
        let [byte] = random_bytes::<1>();
        if byte >= limit {
            continue;
        }
        if code.len() == CODE_HALF {
            code.push('-');
        }
        code.push(char::from(
            CODE_ALPHABET[usize::from(byte) % CODE_ALPHABET.len()],
        ));
    }
    code
}

pub fn qr_rows(text: &str) -> AppResult<Vec<String>> {
    let code =
        QrCode::encode_text(text, QrCodeEcc::Medium).map_err(|_| AppError::internal("TOTP_QR"))?;
    let size = code.size();
    Ok((0..size)
        .map(|y| {
            (0..size)
                .map(|x| if code.get_module(x, y) { '1' } else { '0' })
                .collect()
        })
        .collect())
}

pub fn recovery_codes() -> Vec<String> {
    (0..RECOVERY_CODES).map(|_| recovery_code()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_codes_in_the_current_window_only() -> AppResult<()> {
        let secret = new_secret();
        let totp = authenticator(&secret, "owner@example.com")?;
        let now = OffsetDateTime::now_utc();
        let seconds = u64::try_from(now.unix_timestamp()).unwrap_or_default();
        let code = totp.generate(seconds).to_string();
        assert!(matching_step(&totp, &code, now).is_some());
        let later = now + time::Duration::minutes(5);
        assert_eq!(matching_step(&totp, &code, later), None);
        let url = totp.to_url().map_err(|_| AppError::internal("url"))?;
        assert!(url.starts_with("otpauth://totp/FerroDock"));
        let rows = qr_rows(&url)?;
        assert!(rows.iter().all(|row| row.len() == rows.len()));
        Ok(())
    }

    #[test]
    fn parses_totp_and_recovery_input() {
        assert_eq!(
            parse_factor(" 123 456 "),
            Some(SecondFactor::Totp("123456".to_owned()))
        );
        assert_eq!(
            parse_factor("ABCDE-fghjk"),
            Some(SecondFactor::Recovery("abcdefghjk".to_owned()))
        );
        assert_eq!(parse_factor("12345"), None);
        assert_eq!(parse_factor("abcde-fghi1"), None);
    }

    #[test]
    fn recovery_codes_are_unique_and_parseable() {
        let codes = recovery_codes();
        assert_eq!(codes.len(), RECOVERY_CODES);
        let unique: std::collections::HashSet<_> = codes.iter().collect();
        assert_eq!(unique.len(), RECOVERY_CODES);
        assert!(codes.iter().all(|code| parse_factor(code).is_some()));
    }
}
