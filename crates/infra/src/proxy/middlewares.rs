use serde_json::{Map, Value, json};

use super::traefik::Route;

pub fn https_redirect(app: &str) -> String {
    format!("fd-{app}-https")
}

pub fn auth(app: &str, route: &Route) -> Option<String> {
    route
        .basic_auth
        .as_ref()
        .map(|_| format!("fd-{app}-{}-auth", route.key))
}

pub fn strip(app: &str, route: &Route) -> Option<String> {
    (route.strip_prefix && route.path_prefix != "/")
        .then(|| format!("fd-{app}-{}-strip", route.key))
}

pub fn host_redirect(app: &str, route: &Route) -> Option<String> {
    route
        .redirect_from
        .as_ref()
        .map(|_| format!("fd-{app}-{}-canonical", route.key))
}

pub fn chain(app: &str, route: &Route) -> Vec<String> {
    auth(app, route)
        .into_iter()
        .chain(strip(app, route))
        .collect()
}

fn canonical_redirect(route: &Route, alias: &str) -> Value {
    let scheme = if route.https { "https" } else { "http" };
    json!({ "redirectRegex": {
        "regex": format!("^https?://{}(.*)", alias.replace('.', "\\.")),
        "replacement": format!("{scheme}://{}${{1}}", route.host),
        "permanent": true
    } })
}

fn route_middlewares(middlewares: &mut Map<String, Value>, app: &str, route: &Route) {
    if let (Some(name), Some(user)) = (auth(app, route), &route.basic_auth) {
        middlewares.insert(name, json!({ "basicAuth": { "users": [user] } }));
    }
    if let Some(name) = strip(app, route) {
        middlewares.insert(
            name,
            json!({ "stripPrefix": { "prefixes": [route.path_prefix] } }),
        );
    }
    if let (Some(name), Some(alias)) = (host_redirect(app, route), &route.redirect_from) {
        middlewares.insert(name, canonical_redirect(route, alias));
    }
}

pub fn all(app: &str, routes: &[Route]) -> Map<String, Value> {
    let mut middlewares = Map::new();
    middlewares.insert(
        https_redirect(app),
        json!({ "redirectScheme": { "scheme": "https", "permanent": true } }),
    );
    for route in routes {
        route_middlewares(&mut middlewares, app, route);
    }
    middlewares
}
