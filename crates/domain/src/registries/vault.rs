use std::sync::Arc;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::RegistryRepo;
use ferrodock_db::registries::RegistryRecord;
use ferrodock_infra::docker::{RegistryLogin, RegistryLogins};
use zeroize::Zeroizing;

pub struct RegistryVault {
    pub(super) repo: Arc<dyn RegistryRepo>,
    secrets: SecretBox,
}

impl std::fmt::Debug for RegistryVault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RegistryVault")
    }
}

impl RegistryVault {
    pub fn new(repo: Arc<dyn RegistryRepo>, secrets: SecretBox) -> Self {
        Self { repo, secrets }
    }

    pub async fn logins(&self, organization_id: Id) -> AppResult<RegistryLogins> {
        let records = self.repo.registries(organization_id).await?;
        let logins: AppResult<Vec<_>> = records.iter().map(|record| self.open(record)).collect();
        logins.map(RegistryLogins::new)
    }

    pub(super) fn open(&self, record: &RegistryRecord) -> AppResult<RegistryLogin> {
        let opened = self.secrets.decrypt(&record.password_enc)?;
        let password = std::str::from_utf8(&opened).map_err(AppError::internal)?;
        Ok(RegistryLogin {
            host: record.host.clone(),
            username: record.username.clone(),
            password: Zeroizing::new(password.to_owned()),
        })
    }

    pub(super) fn seal(&self, password: &str) -> AppResult<String> {
        self.secrets.encrypt(password.as_bytes())
    }
}
