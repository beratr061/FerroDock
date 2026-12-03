mod common;
#[path = "common/forge.rs"]
mod forge;
#[path = "common/git.rs"]
mod git;
#[path = "common/pushes.rs"]
mod pushes;

use std::sync::Arc;

use ferrodock_core::AppResult;
use ferrodock_db::PreviewRepo;
use ferrodock_db::pg::PgStore;
use ferrodock_domain::audit::Actor;
use ferrodock_domain::previews::PreviewSettings;
use ferrodock_domain::webhooks::Outcome;
use forge::{HOST, connected_application, preview_service};
use serde_json::{Value, json};
use sqlx::PgPool;

const FIRST: &str = "1111111111111111111111111111111111111111";
const SECOND: &str = "2222222222222222222222222222222222222222";

fn settings() -> PreviewSettings {
    PreviewSettings {
        enabled: true,
        host_pattern: Some("{{app}}-{{pr}}.example.com".to_owned()),
        container_port: 8080,
        service: None,
        https: true,
        max_previews: 1,
        required_label: None,
    }
}

fn opened(number: i64, commit: &str) -> Value {
    json!({
        "action": "opened",
        "repository": { "full_name": "acme/shop" },
        "pull_request": {
            "number": number,
            "title": "Change",
            "html_url": format!("{HOST}/acme/shop/pulls/{number}"),
            "state": "open",
            "labels": [],
            "head": { "ref": "feature", "sha": commit, "repo": { "full_name": "acme/shop" } },
            "base": { "ref": "main", "repo": { "full_name": "acme/shop" } },
        },
    })
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn pull_requests_get_one_preview_each(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let (app, forge) = connected_application(&store, actor).await?;
    let previews = preview_service(&store)?;
    let outcome = forge.send("pull_request", &opened(7, FIRST)).await?;
    assert_eq!(outcome, Outcome::Ignored("ignored_previews_off"));

    previews.replace_settings(actor, app, settings()).await?;
    let outcome = forge.send("pull_request", &opened(7, FIRST)).await?;
    assert!(matches!(outcome, Outcome::Deployed(_)));
    let outcome = forge.send("pull_request", &opened(7, FIRST)).await?;
    assert_eq!(outcome, Outcome::Ignored("ignored_duplicate"));
    let outcome = forge.send("pull_request", &opened(8, FIRST)).await?;
    assert_eq!(outcome, Outcome::Ignored("ignored_preview_limit"));
    let outcome = forge.send("pull_request", &opened(7, SECOND)).await?;
    assert!(matches!(outcome, Outcome::Deployed(_)));

    let running = previews.list(&owner, app).await?;
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].record.commit_sha, SECOND);
    assert_eq!(running[0].branch, "feature");
    let url = running[0].url.as_deref();
    assert_eq!(url, Some("https://shop-7.example.com"));
    let preview = running[0].record.application_id;
    let listed = git::application_service(&store)?
        .get(&owner, preview)
        .await?;
    assert_eq!(listed.preview_of, Some(app));

    let mut closed = opened(7, SECOND);
    closed["action"] = "closed".into();
    closed["pull_request"]["state"] = "closed".into();
    let outcome = forge.send("pull_request", &closed).await?;
    assert_eq!(outcome, Outcome::Ignored("preview_removed"));
    let leaving = store.preview(preview).await?;
    assert_eq!(leaving.map(|preview| preview.removing), Some(true));

    let outcome = forge.send("pull_request", &opened(7, SECOND)).await?;
    assert!(matches!(outcome, Outcome::Deployed(_)));
    let returned = store.preview(preview).await?;
    assert_eq!(returned.map(|preview| preview.removing), Some(false));
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn untrusted_and_unwanted_requests_start_nothing(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let (app, forge) = connected_application(&store, actor).await?;
    let previews = preview_service(&store)?;
    let labelled = PreviewSettings {
        required_label: Some("preview".to_owned()),
        host_pattern: None,
        https: false,
        ..settings()
    };
    previews.replace_settings(actor, app, labelled).await?;

    let mut fork = opened(1, FIRST);
    fork["pull_request"]["head"]["repo"]["full_name"] = "mallory/shop".into();
    let outcome = forge.send("pull_request", &fork).await?;
    assert_eq!(outcome, Outcome::Ignored("ignored_fork"));
    let mut elsewhere = opened(1, FIRST);
    elsewhere["pull_request"]["base"]["ref"] = "develop".into();
    let outcome = forge.send("pull_request", &elsewhere).await?;
    assert_eq!(outcome, Outcome::Ignored("ignored_branch"));
    let outcome = forge.send("pull_request", &opened(1, FIRST)).await?;
    assert_eq!(outcome, Outcome::Ignored("ignored_label"));

    let mut wanted = opened(1, FIRST);
    wanted["action"] = "labeled".into();
    wanted["pull_request"]["labels"] = json!([{ "name": "preview" }]);
    let outcome = forge.send("pull_request", &wanted).await?;
    assert!(matches!(outcome, Outcome::Deployed(_)));
    let running = previews.list(&owner, app).await?;
    let url = running[0].url.as_deref();
    assert_eq!(url, Some("http://shop-pr-1.203.0.113.7.sslip.io"));
    let outcome = forge.send("pull_request", &opened(1, SECOND)).await?;
    assert_eq!(outcome, Outcome::Ignored("preview_removed"));

    let body = opened(1, FIRST).to_string();
    let forged = pushes::signature("guess", body.as_bytes());
    let delivery = pushes::signed("pull_request", &forged, body.as_bytes());
    let refused = forge.hooks.receive(forge.connection, delivery).await;
    assert_eq!(refused.err().map(|e| e.code()), Some("UNAUTHORIZED"));
    Ok(())
}

#[sqlx::test(migrator = "ferrodock_db::pg::MIGRATOR")]
async fn connected_pushes_reach_the_matching_repository(pool: PgPool) -> AppResult<()> {
    let store = Arc::new(PgStore::from_pool(pool));
    let owner = common::sign_up_owner(&store).await?;
    let actor = Actor {
        principal: &owner,
        ip_address: None,
    };
    let (_, forge) = connected_application(&store, actor).await?;
    let push = |repository: &str, message: &str| {
        json!({
            "ref": "refs/heads/main",
            "after": FIRST,
            "repository": { "full_name": repository },
            "head_commit": { "message": message },
        })
    };
    let outcome = forge.send("push", &push("acme/other", "Fix")).await?;
    assert_eq!(outcome, Outcome::Ignored("none"));
    let quiet = push("acme/shop", "Docs [skip ci]");
    let outcome = forge.send("push", &quiet).await?;
    assert_eq!(outcome, Outcome::Ignored("ignored_skip_ci"));
    let outcome = forge.send("push", &push("Acme/Shop", "Fix")).await?;
    assert!(matches!(outcome, Outcome::Deployed(_)));
    Ok(())
}
