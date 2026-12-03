use serde_json::Value;

use super::{Address, ComposeFile, PublishedAddress};

const STACK: &str = r"
x-database: &database
  DB_PASSWORD: $SERVICE_PASSWORD_DB
services:
  web-app:
    image: example/web:1
    container_name: my-web
    environment:
      - SERVICE_URL_WEB_APP_3000
      - PUBLIC_URL=${SERVICE_URL_WEB_APP}
      - HOST_NAME=${SERVICE_FQDN_WEB_APP}
      - API_URL=${SERVICE_URL_API}
      - LOG_LEVEL=${LOG_LEVEL:-info}
      - LICENSE=${LICENSE:?needed}
      - SENTRY_DSN
    volumes:
      - ./uploads:/uploads:ro
      - type: bind
        source: ./conf/app.conf
        target: /etc/app.conf
        content: |
          host $host;
      - type: volume
        source: cache
        target: /cache
        is_directory: true
      - undeclared:/data
  api:
    image: example/api:1
    expose: ['8080']
    environment:
      <<: *database
      MODE: prod
  setup:
    image: example/setup:1
    exclude_from_hc: true
";

fn stack() -> ComposeFile {
    ComposeFile::parse(STACK).unwrap_or_else(|error| unreachable!("{error:?}"))
}

#[test]
fn finds_addresses_secrets_and_settings() {
    let file = stack();
    let address = |name: &str, service: &str, port| Address {
        name: name.to_owned(),
        service: service.to_owned(),
        port: Some(port),
        path: String::new(),
    };
    assert_eq!(
        file.addresses(),
        [
            address("API", "api", 8080),
            address("WEB_APP", "web-app", 3000)
        ]
    );
    let secrets = file.missing_secrets(&std::collections::BTreeMap::new());
    assert_eq!(secrets.keys().collect::<Vec<_>>(), ["SERVICE_PASSWORD_DB"]);
    let settings = file.settings();
    let keys: Vec<(&str, bool)> = settings
        .iter()
        .map(|setting| (setting.key.as_str(), setting.required))
        .collect();
    assert_eq!(
        keys,
        [
            ("LICENSE", true),
            ("LOG_LEVEL", false),
            ("SENTRY_DSN", false)
        ]
    );
}

#[test]
fn addresses_follow_the_published_domains() {
    let published = [PublishedAddress {
        service: "web-app".to_owned(),
        port: 3000,
        host: "shop.example.com".to_owned(),
        url: "https://shop.example.com".to_owned(),
    }];
    let values = stack().address_values(&published);
    let expected = [
        ("SERVICE_FQDN_WEB_APP", "shop.example.com"),
        ("SERVICE_URL_WEB_APP", "https://shop.example.com"),
        ("SERVICE_URL_WEB_APP_3000", "https://shop.example.com"),
    ];
    let values: Vec<(&str, &str)> = values
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    assert_eq!(values, expected);
}

#[test]
fn the_layout_is_a_standard_compose_file() {
    let layout = stack()
        .layout()
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    let document: Value = serde_json::from_str(&layout.document).unwrap_or_default();
    let web = &document["services"]["web-app"];
    assert_eq!(web["volumes"][0], "files-uploads:/uploads:ro");
    assert!(web["volumes"][1].get("content").is_none());
    let file = &layout.files[0];
    assert_eq!(web["volumes"][1]["source"], format!("./{}", file.path));
    assert!(file.path.starts_with("content-") && file.path.ends_with("/conf/app.conf"));
    assert_eq!(file.content, "host $host;\n");
    assert!(web["volumes"][2].get("is_directory").is_none());
    assert_eq!(web["networks"]["default"]["aliases"][0], "my-web");
    assert_eq!(web["restart"], "unless-stopped");
    assert!(document["services"]["setup"].get("restart").is_none());
    let volumes = document["volumes"].as_object().cloned().unwrap_or_default();
    let volumes: Vec<&String> = volumes.keys().collect();
    assert_eq!(volumes, ["cache", "files-uploads", "undeclared"]);
    assert_eq!(
        document["services"]["api"]["environment"]["DB_PASSWORD"],
        "$SERVICE_PASSWORD_DB"
    );
    assert_eq!(layout.one_shot, ["setup"]);
}

#[test]
fn changed_files_are_mounted_from_a_new_place() {
    let path = |stack: &str| {
        let layout = ComposeFile::parse(stack).and_then(|file| file.layout());
        layout.map(|layout| layout.files[0].path.clone()).ok()
    };
    assert_eq!(path(STACK), path(STACK));
    assert_ne!(
        path(STACK),
        path(&STACK.replace("host $host;", "host other;"))
    );
}

#[test]
fn files_cannot_be_written_outside_the_stack() {
    let escaping = STACK.replace("./conf/app.conf", "../../etc/cron.d/job");
    let layout = ComposeFile::parse(&escaping).and_then(|file| file.layout());
    assert_eq!(
        layout.err().map(|error| error.code()),
        Some("BUILD_PATH_INVALID")
    );
}

#[test]
fn files_without_services_are_refused() {
    for content in [
        "",
        "services: {}",
        "services: [a]",
        "- a",
        "services: {web: 1}",
        "a: [b",
    ] {
        assert!(ComposeFile::parse(content).is_err(), "{content}");
    }
}
