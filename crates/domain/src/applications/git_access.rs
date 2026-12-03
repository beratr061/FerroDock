use std::path::Path;

use ferrodock_core::crypto::SecretBox;
use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::ApplicationRepo;
use ferrodock_db::applications::{ApplicationRecord, SourceRecord};
use ferrodock_infra::git::{GitAccess, HttpsLogin};
use zeroize::Zeroizing;

use crate::git_connections::GitConnections;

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
        (repo, secrets): (&dyn ApplicationRepo, &SecretBox),
        connections: &GitConnections,
        record: &ApplicationRecord,
    ) -> AppResult<Self> {
        if let SourceRecord::Git(git) = &record.source
            && let Some(id) = git.connection_id
        {
            return Self::connected(connections, id, &git.url).await;
        }
        let key = record.deploy_key.as_ref();
        let login = match repo.git_credential(record.settings_id()).await? {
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

    pub async fn connected(connections: &GitConnections, id: Id, url: &str) -> AppResult<Self> {
        let login = connections.login(id, url).await?;
        Ok(Self {
            private_key: None,
            login: Some((login.username.to_owned(), login.token)),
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
