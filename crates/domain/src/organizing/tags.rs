use std::collections::{BTreeMap, BTreeSet};

use ferrodock_core::{AppError, AppResult, Id};
use serde_json::json;

use super::service::OrganizingService;
use crate::audit::Actor;
use crate::auth::{Principal, Role};

const MAX_TAGS: usize = 10;
const MAX_TAG_LEN: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    pub applications: Vec<Id>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TagDeployment {
    pub started: usize,
    pub refused: usize,
}

fn clean_tag(tag: &str) -> AppResult<String> {
    let tag = tag.trim().to_lowercase();
    let valid = !tag.is_empty()
        && tag.len() <= MAX_TAG_LEN
        && tag.starts_with(|c: char| c.is_ascii_alphanumeric())
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if valid {
        Ok(tag)
    } else {
        Err(AppError::validation("TAG_INVALID").with_param("max", MAX_TAG_LEN))
    }
}

fn clean_tags(tags: &[String]) -> AppResult<Vec<String>> {
    let tags: BTreeSet<String> = tags
        .iter()
        .map(|tag| clean_tag(tag))
        .collect::<AppResult<_>>()?;
    if tags.len() > MAX_TAGS {
        return Err(AppError::validation("TAG_LIMIT").with_param("max", MAX_TAGS));
    }
    Ok(tags.into_iter().collect())
}

impl OrganizingService {
    pub async fn tags(&self, principal: &Principal) -> AppResult<Vec<Tag>> {
        let tagged = self
            .repos
            .organizing
            .tagged(principal.organization_id)
            .await?;
        let mut tags: BTreeMap<String, Vec<Id>> = BTreeMap::new();
        for entry in tagged {
            if principal.projects.allows(Some(entry.project_id)) {
                tags.entry(entry.tag)
                    .or_default()
                    .push(entry.application_id);
            }
        }
        Ok(tags
            .into_iter()
            .map(|(name, applications)| Tag { name, applications })
            .collect())
    }

    pub async fn set_tags(
        &self,
        actor: Actor<'_>,
        id: Id,
        tags: &[String],
    ) -> AppResult<Vec<String>> {
        self.owned(actor.principal, id).await?;
        let tags = clean_tags(tags)?;
        self.repos.organizing.set_tags(id, &tags).await?;
        self.audit
            .change(actor, "application.tagged", id, json!({ "tags": tags }))
            .await;
        Ok(tags)
    }

    pub async fn deploy_tag(&self, actor: Actor<'_>, name: &str) -> AppResult<TagDeployment> {
        actor.principal.require(Role::Developer)?;
        let tag = self
            .tags(actor.principal)
            .await?
            .into_iter()
            .find(|tag| tag.name == name)
            .ok_or_else(|| AppError::not_found("TAG_NOT_FOUND"))?;
        let mut outcome = TagDeployment {
            started: 0,
            refused: 0,
        };
        for id in tag.applications {
            match self.deployments.deploy(actor, id, false).await {
                Ok(_) => outcome.started += 1,
                Err(error) => {
                    tracing::warn!(code = error.code(), application = %id, "tagged deployment refused");
                    outcome.refused += 1;
                }
            }
        }
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_lowercase_unique_and_limited() {
        let clean = |tags: &[&str]| {
            let tags: Vec<String> = tags.iter().map(|tag| (*tag).to_owned()).collect();
            clean_tags(&tags)
        };
        let tags = clean(&[" API ", "web", "api"]).unwrap_or_default();
        assert_eq!(tags, ["api", "web"]);
        for bad in ["", "a b", "-x", "ş", &"x".repeat(33)] {
            assert!(clean(&[bad]).is_err(), "{bad}");
        }
        let many: Vec<String> = (0..11).map(|index| format!("t{index}")).collect();
        assert!(clean_tags(&many).is_err());
    }
}
