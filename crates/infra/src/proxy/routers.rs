use serde_json::{Map, Value, json};

use super::access_log::router_prefix;
use super::middlewares;
use super::traefik::Route;

const CERT_RESOLVER: &str = "letsencrypt";
const SECURE_ENTRYPOINT: &str = "websecure";
const PLAIN_ENTRYPOINT: &str = "web";

fn rule(host: &str, path_prefix: &str) -> String {
    let host = format!("Host(`{host}`)");
    if path_prefix == "/" {
        host
    } else {
        format!("{host} && PathPrefix(`{path_prefix}`)")
    }
}

fn tls(route: &Route) -> Value {
    if route.lets_encrypt {
        json!({ "certResolver": CERT_RESOLVER })
    } else {
        json!({})
    }
}

fn router(rule: &str, entrypoint: &str, middlewares: &[String], service: &str) -> Value {
    json!({
        "rule": rule,
        "entryPoints": [entrypoint],
        "middlewares": middlewares,
        "service": service,
    })
}

fn secured(mut router: Value, route: &Route) -> Value {
    router["tls"] = tls(route);
    router
}

fn insert_pair(
    routers: &mut Map<String, Value>,
    name: &str,
    rule: &str,
    chain: &[String],
    ctx: (&str, &Route, &str),
) {
    let (app, route, service) = ctx;
    if route.https {
        let secure = secured(router(rule, SECURE_ENTRYPOINT, chain, service), route);
        routers.insert(name.to_owned(), secure);
        let upgrade = [middlewares::https_redirect(app)];
        routers.insert(
            format!("{name}-http"),
            router(rule, PLAIN_ENTRYPOINT, &upgrade, service),
        );
    } else {
        routers.insert(
            name.to_owned(),
            router(rule, PLAIN_ENTRYPOINT, chain, service),
        );
    }
}

fn insert_alias(routers: &mut Map<String, Value>, name: &str, ctx: (&str, &Route, &str)) {
    let (app, route, service) = ctx;
    let (Some(alias), Some(canonical)) =
        (&route.redirect_from, middlewares::host_redirect(app, route))
    else {
        return;
    };
    let alias_rule = rule(alias, "/");
    let chain = [canonical];
    if route.https {
        let secure = secured(
            router(&alias_rule, SECURE_ENTRYPOINT, &chain, service),
            route,
        );
        routers.insert(format!("{name}-alias"), secure);
    }
    routers.insert(
        format!("{name}-alias-http"),
        router(&alias_rule, PLAIN_ENTRYPOINT, &chain, service),
    );
}

pub fn render(app: &str, entries: &[Route], request_log: bool) -> Value {
    let mut routers = Map::new();
    let mut services = Map::new();
    for route in entries {
        let name = router_prefix(app) + &route.key;
        let url = format!("http://{}:{}", route.target, route.port);
        services.insert(
            name.clone(),
            json!({ "loadBalancer": { "servers": [{ "url": url }] } }),
        );
        let chain = middlewares::chain(app, route);
        let main_rule = rule(&route.host, &route.path_prefix);
        insert_pair(&mut routers, &name, &main_rule, &chain, (app, route, &name));
        insert_alias(&mut routers, &name, (app, route, &name));
    }
    for router in routers.values_mut() {
        router["observability"] = json!({ "accessLogs": request_log });
    }
    json!({ "http": { "routers": routers, "services": services, "middlewares": middlewares::all(app, entries) } })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(https: bool, path: &str) -> Route {
        Route {
            key: "d1".to_owned(),
            host: "app.example.com".to_owned(),
            path_prefix: path.to_owned(),
            port: 8080,
            https,
            lets_encrypt: true,
            strip_prefix: false,
            redirect_from: None,
            target: "web-abc-d1".to_owned(),
            basic_auth: None,
        }
    }

    #[test]
    fn renders_https_with_redirect() {
        let config = render("abc", &[route(true, "/api")], false);
        let router = &config["http"]["routers"]["fd-abc-d1"];
        assert_eq!(
            router["rule"],
            "Host(`app.example.com`) && PathPrefix(`/api`)"
        );
        assert_eq!(router["tls"]["certResolver"], "letsencrypt");
        assert_eq!(
            config["http"]["routers"]["fd-abc-d1-http"]["middlewares"][0],
            "fd-abc-https"
        );
        let url = &config["http"]["services"]["fd-abc-d1"]["loadBalancer"]["servers"][0]["url"];
        assert_eq!(url, "http://web-abc-d1:8080");
    }

    #[test]
    fn renders_plain_http_and_external_certificates() {
        let config = render("abc", &[route(false, "/")], false);
        let router = &config["http"]["routers"]["fd-abc-d1"];
        assert_eq!(router["entryPoints"][0], "web");
        assert!(router.get("tls").is_none());
        let external = Route {
            lets_encrypt: false,
            ..route(true, "/")
        };
        let config = render("abc", &[external], false);
        assert_eq!(config["http"]["routers"]["fd-abc-d1"]["tls"], json!({}));
    }

    #[test]
    fn guards_with_basic_auth_and_strips_prefix() {
        let guarded = Route {
            basic_auth: Some("ops:$2b$10$hash".to_owned()),
            strip_prefix: true,
            ..route(false, "/api")
        };
        let config = render("abc", &[guarded], false);
        let chain = &config["http"]["routers"]["fd-abc-d1"]["middlewares"];
        assert_eq!(chain, &json!(["fd-abc-d1-auth", "fd-abc-d1-strip"]));
        let strip = &config["http"]["middlewares"]["fd-abc-d1-strip"]["stripPrefix"]["prefixes"];
        assert_eq!(strip[0], "/api");
        let root = Route {
            strip_prefix: true,
            ..route(true, "/")
        };
        let open = render("abc", &[root], false);
        assert_eq!(
            open["http"]["routers"]["fd-abc-d1"]["middlewares"],
            json!([])
        );
    }

    #[test]
    fn redirects_the_www_alias_to_the_canonical_host() {
        let aliased = Route {
            redirect_from: Some("www.app.example.com".to_owned()),
            ..route(true, "/")
        };
        let config = render("abc", &[aliased], false);
        let alias = &config["http"]["routers"]["fd-abc-d1-alias"];
        assert_eq!(alias["rule"], "Host(`www.app.example.com`)");
        assert_eq!(alias["middlewares"][0], "fd-abc-d1-canonical");
        let redirect = &config["http"]["middlewares"]["fd-abc-d1-canonical"]["redirectRegex"];
        assert_eq!(redirect["regex"], "^https?://www\\.app\\.example\\.com(.*)");
        assert_eq!(redirect["replacement"], "https://app.example.com${1}");
    }

    #[test]
    fn requests_are_logged_only_when_asked() {
        for wanted in [true, false] {
            let config = render("abc", &[route(true, "/")], wanted);
            for router in ["fd-abc-d1", "fd-abc-d1-http"] {
                let logged = &config["http"]["routers"][router]["observability"]["accessLogs"];
                assert_eq!(logged, wanted);
            }
        }
    }
}
