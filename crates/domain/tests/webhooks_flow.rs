#[path = "common/applications.rs"]
mod applications;
mod common;
#[path = "common/git.rs"]
mod git;
#[path = "common/pushes.rs"]
mod pushes;

use std::sync::Arc;

use ferrodock_core::{AppResult, Id};
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::Actor;
use ferrodock_domain::deployments::{DeploySettings, DeployTrigger, DeploymentStatus};
use ferrodock_domain::webhooks::{Delivery, Outcome};
use pushes::{deployment_service, signature, webhook_service};
use sqlx::PgPool;

async fn git_application(store: &Arc<PgStore>, actor: Actor<'_>) -> AppResult<Id> {
    let source = git::git_source("https://github.com/example/shop.git", None);
    git::create_application(store, actor, source).await
}

fn github<'a>(header: &'a str, body: &'a [u8]) -> Delivery<'a> {
    pushes::signed("push", header, body)
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn signed_pushes_to_the_branch_deploy(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let webhooks = webhook_service(&store)?;
    let app = git_application(&store, actor).await?;
    assert!(webhooks.get(&owner, app).await?.is_none());
    let (_, secret) = webhooks.rotate(actor, app).await?;

    let main = br#"{"ref":"refs/heads/main","after":"abc123"}"#;
    let outcome = webhooks
        .receive(app, github(&signature(&secret, main), main))
        .await?;
    assert!(matches!(outcome, Outcome::Deployed(_)));

    let docs = br#"{"ref":"refs/heads/main","after":"0123456789abcdef","commits":[{"added":[],"modified":["docs/a.md"],"removed":[]}]}"#;
    let rules = DeploySettings {
        watch_paths: vec!["src".to_owned()],
        ..DeploySettings::default()
    };
    let deployments = deployment_service(&store);
    deployments.replace_settings(actor, app, rules).await?;
    let outcome = webhooks
        .receive(app, github(&signature(&secret, docs), docs))
        .await?;
    assert_eq!(outcome, Outcome::Ignored("ignored_paths"));
    let history = deployments.list(&owner, app).await?;
    assert_eq!(
        history[0].error_code.as_deref(),
        Some("DEPLOYMENT_SKIPPED_PATHS")
    );
    assert_eq!(history[1].status, DeploymentStatus::Queued);

    let source = br#"{"ref":"refs/heads/main","after":"fedcba9876543210","commits":[{"added":["src/a"],"modified":[],"removed":[]}]}"#;
    let signed = signature(&secret, source);
    let outcome = webhooks.receive(app, github(&signed, source)).await?;
    assert!(matches!(outcome, Outcome::Deployed(_)));
    let outcome = webhooks.receive(app, github(&signed, source)).await?;
    assert_eq!(outcome, Outcome::Ignored("ignored_duplicate"));
    let history = deployments.list(&owner, app).await?;
    assert_eq!(
        history[2].error_code.as_deref(),
        Some("DEPLOYMENT_SUPERSEDED")
    );

    let other = br#"{"ref":"refs/heads/feature","after":"abc123"}"#;
    let outcome = webhooks
        .receive(app, github(&signature(&secret, other), other))
        .await?;
    assert_eq!(outcome, Outcome::Ignored("ignored_branch"));

    let forged = webhooks
        .receive(app, github(&signature("guess", main), main))
        .await;
    assert_eq!(forged.err().map(|e| e.code()), Some("UNAUTHORIZED"));
    let last = webhooks
        .get(&owner, app)
        .await?
        .and_then(|hook| hook.last_outcome);
    assert_eq!(last.as_deref(), Some("rejected"));

    let (_, rotated) = webhooks.rotate(actor, app).await?;
    let stale = webhooks
        .receive(app, github(&signature(&secret, main), main))
        .await;
    assert!(stale.is_err());
    assert!(
        webhooks
            .receive(app, github(&signature(&rotated, main), main))
            .await
            .is_ok()
    );

    webhooks.disable(actor, app).await?;
    let disabled = webhooks
        .receive(app, github(&signature(&rotated, main), main))
        .await;
    assert!(disabled.is_err());
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn tags_deploy_when_the_application_follows_them(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let webhooks = webhook_service(&store)?;
    let deployments = deployment_service(&store);
    let app = git_application(&store, actor).await?;
    let (_, secret) = webhooks.rotate(actor, app).await?;
    let tag = br#"{"ref":"refs/tags/v1.2.0","after":"0123456789abcdef"}"#;
    let signed = signature(&secret, tag);
    let early = webhooks.receive(app, github(&signed, tag)).await?;
    assert_eq!(early, Outcome::Ignored("ignored_tag"));

    let rules = |trigger| DeploySettings {
        trigger,
        ..DeploySettings::default()
    };
    let releases = rules(DeployTrigger::Tag("v*".to_owned()));
    deployments.replace_settings(actor, app, releases).await?;
    let outcome = webhooks.receive(app, github(&signed, tag)).await?;
    assert!(matches!(outcome, Outcome::Deployed(_)));
    let history = deployments.list(&owner, app).await?;
    assert_eq!(history[0].git_tag.as_deref(), Some("v1.2.0"));

    let branch = br#"{"ref":"refs/heads/main","after":"abcdef0123456789"}"#;
    let signed_branch = signature(&secret, branch);
    let outcome = webhooks
        .receive(app, github(&signed_branch, branch))
        .await?;
    assert_eq!(outcome, Outcome::Ignored("ignored_branch"));

    let manual = rules(DeployTrigger::Manual);
    deployments.replace_settings(actor, app, manual).await?;
    let outcome = webhooks
        .receive(app, github(&signed_branch, branch))
        .await?;
    assert_eq!(outcome, Outcome::Ignored("ignored_manual"));
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn registries_deploy_images_with_the_secret_in_the_address(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let webhooks = webhook_service(&store)?;
    let app = applications::application_in(&store, actor, "Images").await?;
    let (_, secret) = webhooks.rotate(actor, app).await?;
    let pushed = |tag: &str| {
        format!(r#"{{"push_data":{{"tag":"{tag}"}},"repository":{{"repo_name":"library/nginx"}}}}"#)
    };

    let outcome = webhooks
        .receive_image(app, &secret, pushed("latest").as_bytes())
        .await?;
    assert!(matches!(outcome, Outcome::Deployed(_)));
    let outcome = webhooks
        .receive_image(app, &secret, pushed("edge").as_bytes())
        .await?;
    assert_eq!(outcome, Outcome::Ignored("ignored_image_tag"));
    let forged = webhooks
        .receive_image(app, "guess", pushed("latest").as_bytes())
        .await;
    assert_eq!(forged.err().map(|e| e.code()), Some("UNAUTHORIZED"));

    let repository = git_application(&store, actor).await?;
    let (_, secret) = webhooks.rotate(actor, repository).await?;
    let mixed_up = webhooks.receive_image(repository, &secret, b"{}").await;
    assert!(mixed_up.is_err());
    Ok(())
}
