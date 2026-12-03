use ferrodock_core::{AppError, AppResult};
use russh::keys::ssh_key::LineEnding;
use russh::keys::{Algorithm, HashAlg, PrivateKey, PublicKey, decode_secret_key};
use zeroize::Zeroizing;

pub struct SshKey {
    pub public_openssh: String,
    pub private_openssh: Zeroizing<String>,
}

impl std::fmt::Debug for SshKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SshKey")
            .field("public_openssh", &self.public_openssh)
            .finish_non_exhaustive()
    }
}

pub(super) fn parse_private(pem: &str) -> AppResult<PrivateKey> {
    PrivateKey::from_openssh(pem)
        .map_err(|error| AppError::validation("SSH_KEY_INVALID").with_source(error))
}

pub(super) fn fingerprint(key: &PublicKey) -> String {
    key.fingerprint(HashAlg::Sha256).to_string()
}

pub fn fingerprint_of(public_key: &str) -> Option<String> {
    PublicKey::from_openssh(public_key)
        .ok()
        .map(|key| fingerprint(&key))
}

pub fn import_key(pem: &str, passphrase: Option<&str>) -> AppResult<SshKey> {
    let key = decode_secret_key(pem.trim(), passphrase)
        .map_err(|error| AppError::validation("SSH_KEY_INVALID").with_source(error))?;
    if !matches!(
        key.algorithm(),
        Algorithm::Ed25519 | Algorithm::Ecdsa { .. }
    ) {
        return Err(AppError::validation("SSH_KEY_UNSUPPORTED"));
    }
    let public = key.public_key().to_openssh().map_err(AppError::internal)?;
    Ok(SshKey {
        public_openssh: public,
        private_openssh: key.to_openssh(LineEnding::LF).map_err(AppError::internal)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::generate_deploy_key;

    #[test]
    fn generated_keys_can_be_imported() -> AppResult<()> {
        let generated = generate_deploy_key("panel");
        let imported = import_key(&generated.private_openssh, None)?;
        assert_eq!(imported.public_openssh, generated.public_openssh);
        assert!(parse_private(&imported.private_openssh).is_ok());
        Ok(())
    }

    #[test]
    fn anything_else_is_refused() {
        let error = import_key("not a key", None).err();
        assert_eq!(error.map(|e| e.code()), Some("SSH_KEY_INVALID"));
    }
}
