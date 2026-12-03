use super::delivery::{Delivery, Event, Push};

const SECRET: &str = "It's a Secret to Everybody";
const BODY: &[u8] = b"Hello, World!";
const GITHUB_EXAMPLE: &str = "757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17";

#[test]
fn github_signature_matches_the_documented_example() {
    let header = format!("sha256={GITHUB_EXAMPLE}");
    let delivery = Delivery {
        hub_signature: Some(&header),
        body: BODY,
        ..Delivery::default()
    };
    assert!(delivery.is_signed_with(SECRET));
    assert!(!delivery.is_signed_with("another secret"));
}

#[test]
fn gitea_and_gitlab_headers_are_accepted() {
    let gitea = Delivery {
        gitea_signature: Some(GITHUB_EXAMPLE),
        body: BODY,
        ..Delivery::default()
    };
    assert!(gitea.is_signed_with(SECRET));
    let gitlab = Delivery {
        gitlab_token: Some(SECRET),
        body: BODY,
        ..Delivery::default()
    };
    assert!(gitlab.is_signed_with(SECRET));
    assert!(!gitlab.is_signed_with("It's a Secret to Everybody!"));
}

#[test]
fn unsigned_or_tampered_deliveries_are_refused() {
    assert!(!Delivery::default().is_signed_with(SECRET));
    let header = format!("sha256={GITHUB_EXAMPLE}");
    let tampered = Delivery {
        hub_signature: Some(&header),
        body: b"Hello, World?",
        ..Delivery::default()
    };
    assert!(!tampered.is_signed_with(SECRET));
    let empty = Delivery {
        hub_signature: Some("sha256="),
        body: BODY,
        ..Delivery::default()
    };
    assert!(!empty.is_signed_with(SECRET));
}

fn push(body: &str) -> Option<Push> {
    Delivery {
        body: body.as_bytes(),
        ..Delivery::default()
    }
    .push()
}

#[test]
fn push_payloads_are_read() {
    assert_eq!(
        push(r#"{"ref":"refs/heads/main","after":"abc123"}"#),
        Some(Push::Branch {
            name: "main".to_owned(),
            commit: "abc123".to_owned()
        })
    );
    assert_eq!(
        push(r#"{"ref":"refs/tags/v1","after":"abc"}"#),
        Some(Push::Tag {
            name: "v1".to_owned(),
            commit: "abc".to_owned()
        })
    );
    assert_eq!(
        push(r#"{"ref":"refs/tags/v1","after":"7a90","checkout_sha":"c0117"}"#),
        Some(Push::Tag {
            name: "v1".to_owned(),
            commit: "c0117".to_owned()
        })
    );
    assert_eq!(
        push(r#"{"ref":"refs/heads/main","after":"0000000000000000000000000000000000000000"}"#),
        Some(Push::Deleted)
    );
    assert_eq!(push("not json"), None);
}

#[test]
fn events_are_named_per_provider() {
    let named = |event| Delivery {
        event: Some(event),
        ..Delivery::default()
    };
    assert_eq!(named("push").event(), Event::Push);
    assert_eq!(named("Push Hook").event(), Event::Push);
    assert_eq!(named("ping").event(), Event::Ping);
    assert_eq!(named("Tag Push Hook").event(), Event::Push);
    assert_eq!(named("pull_request").event(), Event::PullRequest);
    assert_eq!(named("Merge Request Hook").event(), Event::PullRequest);
    assert_eq!(named("pull_request_review").event(), Event::Other);
}

#[test]
fn bitbucket_pushes_are_read() {
    let branch = r#"{"push":{"changes":[{"new":{"type":"branch","name":"main","target":{"hash":"9f1c"}}}]}}"#;
    assert_eq!(
        push(branch),
        Some(Push::Branch {
            name: "main".to_owned(),
            commit: "9f1c".to_owned()
        })
    );
    let tag = r#"{"push":{"changes":[{"new":{"type":"tag","name":"v1"}}]}}"#;
    assert_eq!(
        push(tag),
        Some(Push::Tag {
            name: "v1".to_owned(),
            commit: String::new()
        })
    );
    let deleted = r#"{"push":{"changes":[{"new":null,"old":{"type":"branch","name":"main"}}]}}"#;
    assert_eq!(push(deleted), Some(Push::Deleted));
    let named = Delivery {
        event: Some("repo:push"),
        ..Delivery::default()
    };
    assert_eq!(named.event(), Event::Push);
}

#[test]
fn changed_files_are_read_only_when_complete() {
    let files = |body: &str| {
        Delivery {
            body: body.as_bytes(),
            ..Delivery::default()
        }
        .changed_files()
    };
    let commits = r#""commits":[{"added":["a"],"modified":["b/c"],"removed":[]},{"added":[],"modified":[],"removed":["d"]}]"#;
    let expected = Some(vec!["a".to_owned(), "b/c".to_owned(), "d".to_owned()]);
    assert_eq!(files(&format!("{{{commits}}}")), expected);
    assert_eq!(
        files(&format!(r#"{{"total_commits_count":2,{commits}}}"#)),
        expected
    );
    assert_eq!(
        files(&format!(r#"{{"total_commits_count":21,{commits}}}"#)),
        None
    );
    assert_eq!(files(&format!(r#"{{"forced":true,{commits}}}"#)), None);
    assert_eq!(
        files(&format!(r#"{{"before":"0000000000",{commits}}}"#)),
        None
    );
    assert_eq!(files(r#"{"commits":[]}"#), None);
    assert_eq!(files(r#"{"commits":[{"id":"x"}]}"#), None);
    assert_eq!(files(r#"{"push":{"changes":[]}}"#), None);
}
