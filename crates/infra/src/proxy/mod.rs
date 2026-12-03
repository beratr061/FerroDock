mod dns;
mod host;
mod middlewares;
mod routers;
mod traefik;

pub use dns::{DnsReport, DnsVerdict, check_dns, is_cloudflare};
pub use host::{normalize_host, normalize_path_prefix};
pub use routers::render;
pub use traefik::{ProxyRoutes, REMOTE_PROXY_DIR, Route};
