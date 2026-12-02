use super::*;

const NOW: i64 = 1_000_000;

fn container(state: ContainerSummaryStateEnum, label: (&str, &str)) -> ContainerSummary {
    ContainerSummary {
        state: Some(state),
        labels: Some(HashMap::from([(label.0.to_owned(), label.1.to_owned())])),
        ..ContainerSummary::default()
    }
}

#[test]
fn only_foreign_stopped_containers_are_leftovers() {
    let exited = ContainerSummaryStateEnum::EXITED;
    let foreign = container(exited, ("maintainer", "someone"));
    assert!(is_leftover_container(&foreign));
    for label in [
        ("ferrodock.managed", "true"),
        ("ferrodock.application", "id"),
        (COMPOSE_PROJECT_LABEL, CONTROL_PLANE_PROJECT),
    ] {
        assert!(!is_leftover_container(&container(exited, label)));
    }
    let running = container(ContainerSummaryStateEnum::RUNNING, ("a", "b"));
    assert!(!is_leftover_container(&running));
}

#[test]
fn containers_settle_an_hour_after_they_stop() {
    let long_ago = Some(0);
    assert!(is_settled(long_ago, Some("1970-01-12T11:46:40Z"), NOW));
    assert!(!is_settled(long_ago, Some("1970-01-12T13:40:00.5Z"), NOW));
    assert!(is_settled(
        Some(NOW - 7200),
        Some("0001-01-01T00:00:00Z"),
        NOW
    ));
    assert!(!is_settled(Some(NOW - 10), None, NOW));
    assert!(!is_settled(None, None, NOW));
}

#[test]
fn images_are_matched_by_id_or_tag() {
    let image = ImageSummary {
        id: "sha256:a".to_owned(),
        repo_tags: vec!["fd/app:1".to_owned()],
        ..ImageSummary::default()
    };
    for reference in ["sha256:a", "fd/app:1"] {
        assert!(is_listed(&image, &HashSet::from([reference.to_owned()])));
    }
    assert!(!is_listed(&image, &HashSet::from(["fd/app:2".to_owned()])));
}

#[test]
fn shared_and_connected_networks_stay() {
    let network = |name: &str| Network {
        name: Some(name.to_owned()),
        scope: Some("local".to_owned()),
        ..Network::default()
    };
    let connected = HashSet::from(["used"]);
    assert!(is_unused_network(&network("old_default"), &connected));
    for kept in ["used", "bridge", WORKLOAD_NETWORK] {
        assert!(!is_unused_network(&network(kept), &connected), "{kept}");
    }
}
