use axum::http::Method;
use ferrodock_domain::auth::KeyScope;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Area {
    Shared,
    Project,
    Organization,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Rule {
    pub area: Area,
    pub scope: KeyScope,
    pub session_only: bool,
    pub sensitive: bool,
}

const API_ROOT: &str = "/api/v1";

const PROJECT_ROOTS: &[&str] = &[
    "projects",
    "environments",
    "applications",
    "databases",
    "deployments",
    "previews",
    "backup-runs",
    "tasks",
    "task-runs",
];

const SHARED_PATHS: &[&str] = &[
    "/projects",
    "/applications/detect-build",
    "/shared-variables",
    "/shared-variables/{key}/reveal",
    "/database-engines",
    "/deployments",
    "/services",
    "/tags",
    "/tags/{name}/deploy",
    "/templates",
    "/templates/{id}",
    "/terminal",
    "/ws",
];

const SHARED_LISTS: &[&str] = &[
    "/servers",
    "/backup-destinations",
    "/git-connections",
    "/git-connections/{id}/repositories",
    "/git-connections/{id}/branches",
];

const OWN_MEMBERSHIP: &[(&str, &str)] = &[
    ("POST", "/organizations/{id}/switch"),
    ("DELETE", "/members/{id}"),
];

const SESSION_ONLY_ROOTS: &[&str] = &[
    "api-keys",
    "auth",
    "invitations",
    "members",
    "organizations",
];

const REVEALING_PATHS: &[&str] = &[
    "/applications/{id}/compose-content",
    "/applications/{id}/files/read",
    "/applications/{id}/variables/{key}/reveal",
    "/databases/{id}/credentials",
    "/shared-variables/{key}/reveal",
    "/system/backups/{name}",
    "/system/master-key",
];

const DEPLOYING_PATHS: &[&str] = &[
    "/applications/{id}/actions",
    "/applications/{id}/deployments",
    "/databases/{id}/actions",
    "/deployments/{id}/cancel",
    "/deployments/{id}/rollback",
    "/tags/{name}/deploy",
];

const SENSITIVE_DELETES: &[&str] = &[
    "/applications/{id}",
    "/backup-destinations/{id}",
    "/backup-runs/{id}",
    "/databases/{id}",
    "/git-connections/{id}",
    "/members/{id}",
    "/organizations",
    "/projects/{id}",
    "/projects/{id}/environments/{environment_id}",
    "/registries/{id}",
    "/servers/{id}",
    "/ssh-keys/{id}",
    "/system/backups/{name}",
];

const SENSITIVE_CHANGES: &[&str] = &[
    "/api-keys",
    "/applications/{id}/compose-trust",
    "/backup-runs/{id}/restore",
    "/invitations",
    "/members/{id}",
    "/organizations",
    "/panel-terminal",
];

fn area_of(method: &Method, path: &str, root: &str) -> Area {
    let reads = method == Method::GET;
    let personal = SESSION_ONLY_ROOTS[..2].contains(&root);
    let listed = SHARED_PATHS.contains(&path) && (reads || path != "/projects");
    if personal || listed || (reads && SHARED_LISTS.contains(&path)) {
        Area::Shared
    } else if PROJECT_ROOTS.contains(&root) {
        Area::Project
    } else if OWN_MEMBERSHIP.contains(&(method.as_str(), path)) {
        Area::Shared
    } else {
        Area::Organization
    }
}

fn scope_of(method: &Method, path: &str) -> KeyScope {
    let reads = method == Method::GET;
    if method == Method::DELETE {
        KeyScope::Delete
    } else if REVEALING_PATHS.contains(&path) {
        KeyScope::ReadSensitive
    } else if reads && path != "/terminal" {
        KeyScope::Read
    } else if DEPLOYING_PATHS.contains(&path) {
        KeyScope::Deploy
    } else {
        KeyScope::Write
    }
}

pub(super) fn rule_for(method: &Method, matched: &str) -> Rule {
    let path = matched.strip_prefix(API_ROOT).unwrap_or(matched);
    let root = path.split('/').nth(1).unwrap_or_default();
    let reads = method == Method::GET;
    let sensitive = if method == Method::DELETE {
        SENSITIVE_DELETES.contains(&path)
    } else {
        !reads && SENSITIVE_CHANGES.contains(&path)
    };
    Rule {
        area: area_of(method, path, root),
        scope: scope_of(method, path),
        session_only: !reads && SESSION_ONLY_ROOTS.contains(&root),
        sensitive,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(method: &Method, path: &str) -> Rule {
        rule_for(method, &format!("{API_ROOT}{path}"))
    }

    #[test]
    fn unknown_paths_are_closed_to_limited_members() {
        for path in ["/system/update", "/docker/containers", "/audit-logs", "/x"] {
            assert_eq!(rule(&Method::GET, path).area, Area::Organization, "{path}");
        }
        for path in ["/services", "/deployments"] {
            assert_eq!(rule(&Method::GET, path).area, Area::Shared, "{path}");
        }
        assert_eq!(rule(&Method::POST, "/servers").area, Area::Organization);
        assert_eq!(rule(&Method::POST, "/projects").area, Area::Project);
        assert_eq!(
            rule(&Method::PATCH, "/applications/{id}").area,
            Area::Project
        );
    }

    #[test]
    fn scopes_follow_what_a_request_does() {
        let cases = [
            (Method::GET, "/applications/{id}", KeyScope::Read),
            (
                Method::POST,
                "/databases/{id}/credentials",
                KeyScope::ReadSensitive,
            ),
            (
                Method::GET,
                "/system/backups/{name}",
                KeyScope::ReadSensitive,
            ),
            (
                Method::POST,
                "/applications/{id}/deployments",
                KeyScope::Deploy,
            ),
            (Method::POST, "/tags/{name}/deploy", KeyScope::Deploy),
            (Method::POST, "/applications/{id}/actions", KeyScope::Deploy),
            (
                Method::GET,
                "/applications/{id}/compose-content",
                KeyScope::ReadSensitive,
            ),
            (Method::PUT, "/applications/{id}/variables", KeyScope::Write),
            (Method::GET, "/terminal", KeyScope::Write),
            (Method::DELETE, "/databases/{id}", KeyScope::Delete),
        ];
        for (method, path, scope) in cases {
            assert_eq!(rule(&method, path).scope, scope, "{method} {path}");
        }
    }

    #[test]
    fn keys_cannot_create_keys_or_members() {
        for path in ["/api-keys", "/invitations", "/auth/confirm"] {
            assert!(rule(&Method::POST, path).session_only, "{path}");
        }
        assert!(!rule(&Method::GET, "/auth/me").session_only);
    }

    #[test]
    fn destructive_requests_need_a_fresh_password() {
        assert!(rule(&Method::DELETE, "/projects/{id}").sensitive);
        assert!(rule(&Method::POST, "/api-keys").sensitive);
        assert!(!rule(&Method::GET, "/api-keys").sensitive);
        assert!(!rule(&Method::DELETE, "/tasks/{id}").sensitive);
    }
}
