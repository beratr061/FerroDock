use ferrodock_core::AppResult;
use ferrodock_db::applications::{ApplicationRecord, SourceRecord};
use ferrodock_db::domains::DomainRecord;
use ferrodock_infra::docker::{
    MAINTENANCE_HOST, MAINTENANCE_PORT, application_key, compose_service_alias, network_alias,
    short_key,
};
use ferrodock_infra::proxy::{ProxyRoutes, Route};

use super::input::alias_host;

pub fn is_compose(application: &ApplicationRecord) -> bool {
    match &application.source {
        SourceRecord::Git(git) => git.build_kind == "compose",
        SourceRecord::Compose(_) => true,
        SourceRecord::Image(_) => false,
    }
}

fn target(application: &ApplicationRecord, domain: &DomainRecord) -> Option<String> {
    if is_compose(application) {
        let service = domain.service.as_deref()?;
        return Some(compose_service_alias(application.id, service));
    }
    Some(
        application
            .active_container
            .clone()
            .unwrap_or_else(|| network_alias(application.id)),
    )
}

pub fn routes_for(application: &ApplicationRecord, domains: Vec<DomainRecord>) -> Vec<Route> {
    domains
        .into_iter()
        .filter(|domain| domain.options.enabled)
        .filter_map(|domain| {
            let basic_auth = domain
                .basic_auth_user
                .as_ref()
                .zip(domain.basic_auth_hash.as_ref())
                .map(|(user, hash)| format!("{user}:{hash}"));
            let redirect_from = domain
                .options
                .redirect_www
                .then(|| alias_host(&domain.host));
            let (target, port) = if domain.maintenance {
                (MAINTENANCE_HOST.to_owned(), MAINTENANCE_PORT)
            } else {
                (target(application, &domain)?, domain.container_port)
            };
            Some(Route {
                basic_auth,
                redirect_from,
                lets_encrypt: domain.options.certificate == "letsencrypt",
                strip_prefix: domain.options.strip_prefix,
                key: short_key(domain.id, 8),
                target,
                host: domain.host,
                path_prefix: domain.path_prefix,
                port,
                https: domain.https,
            })
        })
        .collect()
}

pub async fn publish_routes(
    proxy: &ProxyRoutes,
    application: &ApplicationRecord,
    domains: Vec<DomainRecord>,
) -> AppResult<()> {
    let routes = routes_for(application, domains);
    proxy
        .publish(
            &application_key(application.id),
            &routes,
            application.request_log,
        )
        .await
}
