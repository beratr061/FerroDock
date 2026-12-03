use ferrodock_core::{AppError, AppResult, Id};
use ferrodock_db::applications::SourceRecord;
use serde_json::Value;
use subtle::ConstantTimeEq;

use super::service::{Outcome, WebhookService, rejected};

const TAG_POINTERS: [&str; 3] = [
    "/push_data/tag",
    "/registry_package/package_version/container_metadata/tag/name",
    "/package/package_version/container_metadata/tag/name",
];

fn tag_of(image: &str) -> Option<&str> {
    if image.contains('@') {
        return None;
    }
    let name = image.rsplit('/').next().unwrap_or(image);
    Some(name.split_once(':').map_or("latest", |(_, tag)| tag))
}

fn announced_tag(body: &[u8]) -> Option<String> {
    let payload: Value = serde_json::from_slice(body).ok()?;
    TAG_POINTERS
        .iter()
        .find_map(|pointer| payload.pointer(pointer)?.as_str())
        .filter(|tag| !tag.is_empty())
        .map(str::to_owned)
}

impl WebhookService {
    pub async fn receive_image(
        &self,
        application_id: Id,
        token: &str,
        body: &[u8],
    ) -> AppResult<Outcome> {
        let target = self
            .webhooks
            .target(application_id)
            .await?
            .ok_or_else(rejected)?;
        let secret = self.secrets.decrypt(&target.secret_enc)?;
        if !bool::from(secret.as_slice().ct_eq(token.as_bytes())) {
            return Err(rejected());
        }
        let application = self
            .applications
            .find(target.organization_id, application_id)
            .await?
            .ok_or_else(rejected)?;
        let SourceRecord::Image(image) = &application.source else {
            return Err(AppError::validation("WEBHOOK_NOT_APPLICABLE"));
        };
        let announced = announced_tag(body);
        let outcome = if announced.is_some() && announced.as_deref() != tag_of(image) {
            Outcome::Ignored("ignored_image_tag")
        } else {
            self.deployments
                .deploy_image_update(target.organization_id, &application)
                .await?
                .into()
        };
        self.webhooks
            .record_delivery(application_id, outcome.label())
            .await?;
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_tags_are_read_from_references() {
        assert_eq!(tag_of("nginx"), Some("latest"));
        assert_eq!(tag_of("ghcr.io:443/acme/web:1.2"), Some("1.2"));
        assert_eq!(tag_of("registry:5000/web"), Some("latest"));
        assert_eq!(tag_of("web@sha256:abc"), None);
    }

    #[test]
    fn registries_name_the_pushed_tag() {
        let hub = br#"{"push_data":{"tag":"1.2"},"repository":{"repo_name":"acme/web"}}"#;
        assert_eq!(announced_tag(hub).as_deref(), Some("1.2"));
        let ghcr = br#"{"registry_package":{"package_version":{"container_metadata":{"tag":{"name":"edge"}}}}}"#;
        assert_eq!(announced_tag(ghcr).as_deref(), Some("edge"));
        assert_eq!(announced_tag(b""), None);
    }
}
