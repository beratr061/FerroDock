use std::collections::BTreeMap;
use std::net::IpAddr;

use ferrodock_core::{AppError, AppResult, Id};
use serde_json::json;

use super::report::Answers;
use super::service::ServerService;
use crate::audit::Actor;
use crate::auth::Role;

const AUDIT: &str = include_str!("scripts/audit.sh");
const AS_ROOT_IF_POSSIBLE: &str = "if [ \"$(id -u)\" != 0 ] && sudo -n true 2>/dev/null; \
    then exec sudo -n sh -s; else exec sh -s; fi";
const WEB_PORTS: &[u16] = &[80, 443];
const DEFAULT_SSH_PORT: u16 = 22;
const SAFE_ROOT_LOGIN: &[&str] = &[
    "no",
    "prohibit-password",
    "without-password",
    "forced-commands-only",
];
const DANGEROUS_PORTS: &[u16] = &[
    21, 23, 111, 139, 445, 873, 1433, 2375, 2379, 3306, 3389, 5432, 5900, 5984, 6379, 8086, 9200,
    10250, 11211, 27017,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Safety {
    Good,
    Warning,
    Risk,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Exposure {
    Internal,
    Expected,
    Unusual,
    Dangerous,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPort {
    pub protocol: String,
    pub port: u16,
    pub process: Option<String>,
    pub exposure: Exposure,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardeningReport {
    pub complete: bool,
    pub firewall: Safety,
    pub root_login: Safety,
    pub password_login: Safety,
    pub intrusion_guard: Safety,
    pub automatic_updates: Safety,
    pub updates: Safety,
    pub pending_updates: Option<u64>,
    pub security_updates: Option<u64>,
    pub reboot_required: bool,
    pub ports: Vec<OpenPort>,
}

fn rated(value: Option<&str>, good: &[&str], bad: Safety) -> Safety {
    match value {
        None => Safety::Unknown,
        Some(value) if good.contains(&value) => Safety::Good,
        Some(_) => bad,
    }
}

fn reachable_from_outside(address: &str) -> bool {
    let bare = address.split('%').next().unwrap_or(address);
    match bare.trim_matches(['[', ']']).parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => !(ip.is_loopback() || ip.is_private() || ip.is_link_local()),
        Ok(IpAddr::V6(ip)) => {
            !(ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local())
        }
        Err(_) => true,
    }
}

fn exposure(address: &str, port: u16, ssh_port: u16) -> Exposure {
    if !reachable_from_outside(address) {
        Exposure::Internal
    } else if port == ssh_port || WEB_PORTS.contains(&port) {
        Exposure::Expected
    } else if DANGEROUS_PORTS.contains(&port) {
        Exposure::Dangerous
    } else {
        Exposure::Unusual
    }
}

fn open_port(line: &str, ssh_port: u16) -> Option<OpenPort> {
    let mut words = line.strip_prefix("port=")?.splitn(3, ' ');
    let protocol = words.next()?.to_owned();
    let (address, port) = words.next()?.rsplit_once(':')?;
    let port = port.parse().ok()?;
    let process = words.next().map(str::trim).filter(|name| !name.is_empty());
    Some(OpenPort {
        exposure: exposure(address, port, ssh_port),
        process: process.map(str::to_owned),
        protocol,
        port,
    })
}

fn open_ports(output: &str, ssh_port: u16) -> Vec<OpenPort> {
    let mut worst: BTreeMap<(u16, String), OpenPort> = BTreeMap::new();
    for port in output.lines().filter_map(|line| open_port(line, ssh_port)) {
        let known = worst
            .entry((port.port, port.protocol.clone()))
            .or_insert_with(|| port.clone());
        if port.exposure > known.exposure {
            *known = port;
        }
    }
    let mut ports: Vec<OpenPort> = worst.into_values().collect();
    ports.sort_by_key(|port| std::cmp::Reverse(port.exposure));
    ports
}

fn updates(pending: Option<u64>, security: Option<u64>) -> Safety {
    match (pending, security) {
        (None, _) => Safety::Unknown,
        (_, Some(security)) if security > 0 => Safety::Risk,
        (Some(0), _) => Safety::Good,
        _ => Safety::Warning,
    }
}

fn summarize(output: &str, ssh_port: u16) -> HardeningReport {
    let answers = Answers::parse(output);
    let pending_updates = answers.number("updates");
    let security_updates = answers.number("security_updates");
    let switched_on = |key| rated(answers.text(key), &["on"], Safety::Warning);
    HardeningReport {
        complete: answers.has("administrator"),
        firewall: rated(answers.text("firewall"), &["on"], Safety::Risk),
        root_login: rated(
            answers.text("permitrootlogin"),
            SAFE_ROOT_LOGIN,
            Safety::Risk,
        ),
        password_login: rated(
            answers.text("passwordauthentication"),
            &["no"],
            Safety::Risk,
        ),
        intrusion_guard: switched_on("intrusion_guard"),
        automatic_updates: switched_on("automatic_updates"),
        updates: updates(pending_updates, security_updates),
        pending_updates,
        security_updates,
        reboot_required: answers.has("reboot_required"),
        ports: open_ports(output, ssh_port),
    }
}

impl ServerService {
    pub async fn hardening(
        &self,
        actor: Actor<'_>,
        server_id: Option<Id>,
    ) -> AppResult<HardeningReport> {
        actor.principal.require(Role::Owner)?;
        let fleet = &self.parts.fleet;
        let report = if let Some(id) = server_id {
            let server = self.owned(actor.principal, id).await?;
            if server.host_key.is_none() {
                return Err(AppError::conflict("SERVER_NOT_READY"));
            }
            let output = fleet
                .ssh(&server)
                .await?
                .run_with(AS_ROOT_IF_POSSIBLE, AUDIT.as_bytes(), &mut |_| {})
                .await?
                .ok("SERVER_AUDIT_FAILED")?;
            summarize(&output.text(), server.port)
        } else {
            actor.principal.require_panel(Role::Owner)?;
            let output = fleet.panel().docker.run_on_host(AUDIT).await?;
            summarize(&output, DEFAULT_SSH_PORT)
        };
        let id = server_id.unwrap_or(actor.principal.organization_id);
        let metadata = json!({ "panel": server_id.is_none() });
        self.parts
            .audit
            .change(actor, "server.audited", id, metadata)
            .await;
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTPUT: &str = "administrator=yes\nfirewall=off\npermitrootlogin=prohibit-password\n\
        passwordauthentication=yes\nintrusion_guard=off\nupdates=12\nsecurity_updates=3\n\
        automatic_updates=on\nreboot_required=yes\n\
        port=tcp 0.0.0.0:22 sshd\nport=tcp [::]:22 sshd\nport=tcp 127.0.0.1:5432 postgres\n\
        port=tcp *:6379 redis-server\nport=udp 127.0.0.53%lo:53 systemd-resolve\n\
        port=tcp 172.17.0.1:9000 \nport=tcp 0.0.0.0:8080 node\nport=tcp broken\n";

    #[test]
    fn settings_are_rated() {
        let report = summarize(OUTPUT, 22);
        assert!(report.complete && report.reboot_required);
        assert_eq!(report.firewall, Safety::Risk);
        assert_eq!(report.root_login, Safety::Good);
        assert_eq!(report.password_login, Safety::Risk);
        assert_eq!(report.intrusion_guard, Safety::Warning);
        assert_eq!(report.updates, Safety::Risk);
        assert_eq!(summarize("", 22).password_login, Safety::Unknown);
    }

    #[test]
    fn ports_are_listed_once_with_the_most_exposed_first() {
        let ports = summarize(OUTPUT, 22).ports;
        let shown: Vec<(u16, Exposure)> = ports
            .iter()
            .map(|port| (port.port, port.exposure))
            .collect();
        assert_eq!(
            shown,
            [
                (6379, Exposure::Dangerous),
                (8080, Exposure::Unusual),
                (22, Exposure::Expected),
                (53, Exposure::Internal),
                (5432, Exposure::Internal),
                (9000, Exposure::Internal),
            ]
        );
        assert_eq!(ports[0].process.as_deref(), Some("redis-server"));
        assert_eq!(ports[5].process, None);
    }
}
