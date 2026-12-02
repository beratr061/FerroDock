use std::collections::HashMap;

use bollard::query_parameters::{ListImagesOptionsBuilder, TagImageOptionsBuilder};
use ferrodock_core::{AppError, AppResult};

use super::{APPLICATION_LABEL, DockerEngine, docker_error};

pub const COMMIT_LABEL: &str = "ferrodock.commit";
pub const BUILD_LABEL: &str = "ferrodock.build";

#[derive(Debug, Clone, Copy)]
pub struct BuildIdentity<'a> {
    pub application_id: &'a str,
    pub commit: &'a str,
    pub fingerprint: &'a str,
}

impl BuildIdentity<'_> {
    pub fn labels(&self) -> [(&str, &str); 3] {
        [
            (APPLICATION_LABEL, self.application_id),
            (COMMIT_LABEL, self.commit),
            (BUILD_LABEL, self.fingerprint),
        ]
    }
}

impl DockerEngine {
    pub async fn find_build(&self, identity: BuildIdentity<'_>) -> AppResult<Option<String>> {
        let wanted = identity
            .labels()
            .map(|(key, value)| format!("{key}={value}"));
        let options = ListImagesOptionsBuilder::new()
            .filters(&HashMap::from([("label", wanted.to_vec())]))
            .build();
        let images = self
            .client
            .list_images(Some(options))
            .await
            .map_err(docker_error)?;
        Ok(images
            .into_iter()
            .max_by_key(|image| image.created)
            .map(|image| image.id))
    }

    pub async fn tag_image(&self, image: &str, reference: &str) -> AppResult<()> {
        let (repository, tag) = reference
            .rsplit_once(':')
            .ok_or_else(|| AppError::validation("IMAGE_INVALID"))?;
        let options = TagImageOptionsBuilder::new()
            .repo(repository)
            .tag(tag)
            .build();
        self.client
            .tag_image(image, Some(options))
            .await
            .map_err(docker_error)
    }
}
