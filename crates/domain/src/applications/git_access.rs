use std::path::Path;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::{AppError, AppResult};
use ferrodock_db::ApplicationRepo;
use ferrodock_db::applications::ApplicationRecord;
use ferrodock_infra::git::{GitAccess, HttpsLogin};
use zeroize::Zeroizing;

#[derive(Default)]
pub struct GitSecrets {
    private_key: Option<Zeroizing<Vec<u8>>>,
    login: Option<(String, Zeroizing<String>)>,
}

impl std::fmt::Debug for GitSecrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GitSecrets")
    }
}

impl GitSecrets {
    pub async fn open(
        repo: &dyn ApplicationRepo,
        secrets: &SecretBox,
        record: &ApplicationRecord,
    ) -> AppResult<Self> {
        let key = record.deploy_key.as_ref();
        let login = match repo.git_credential(record.id).await? {
            Some(credential) => {
                let token = secrets.decrypt(&credential.token_enc)?;
                let token = String::from_utf8(token.to_vec())
                    .map_err(|_| AppError::validation("SECRET_CORRUPTED"))?;
                Some((credential.username, Zeroizing::new(token)))
            }
            None => None,
        };
        Ok(Self {
            private_key: key
                .map(|key| secrets.decrypt(&key.private_enc))
                .transpose()?,
            login,
        })
    }

    pub fn access<'a>(&'a self, url: &'a str, known_hosts: &'a Path) -> GitAccess<'a> {
        GitAccess {
            url,
            private_key: self.private_key.as_deref().map(Vec::as_slice),
            https_login: self.login.as_ref().map(|(username, token)| HttpsLogin {
                username,
                token: token.as_str(),
            }),
            known_hosts,
        }
    }
}
