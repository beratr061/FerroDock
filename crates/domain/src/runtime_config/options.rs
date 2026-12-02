use std::net::IpAddr;

use ferrodock_core::{AppError, AppResult};
use ferrodock_db::runtime_config::ContainerOptions;

const MAX_HOSTS: usize = 20;
const MAX_HOST_CHARS: usize = 253;
const SHM_SIZE_MB: std::ops::RangeInclusive<u32> = 1..=65_536;
const NOFILE: std::ops::RangeInclusive<u32> = 64..=1_048_576;
const HOST_GATEWAY: &str = "host-gateway";
const GRANTABLE: [&str; 6] = [
    "IPC_LOCK",
    "NET_ADMIN",
    "SYS_NICE",
    "SYS_PTRACE",
    "SYS_RESOURCE",
    "SYS_TIME",
];
const DROPPABLE: [&str; 15] = [
    "ALL",
    "AUDIT_WRITE",
    "CHOWN",
    "DAC_OVERRIDE",
    "FOWNER",
    "FSETID",
    "KILL",
    "MKNOD",
    "NET_BIND_SERVICE",
    "NET_RAW",
    "SETFCAP",
    "SETGID",
    "SETPCAP",
    "SETUID",
    "SYS_CHROOT",
];

fn limit(
    value: Option<u32>,
    range: &std::ops::RangeInclusive<u32>,
    field: &'static str,
) -> AppResult<Option<u32>> {
    if value.is_some_and(|value| !range.contains(&value)) {
        return Err(AppError::validation("WORKLOAD_VALUE_INVALID")
            .with_param("field", field)
            .with_param("min", *range.start())
            .with_param("max", *range.end()));
    }
    Ok(value)
}

fn capabilities(names: &[String], allowed: &[&str]) -> AppResult<Vec<String>> {
    let mut clean: Vec<String> = Vec::new();
    for name in names {
        let upper = name.trim().to_ascii_uppercase();
        let name = upper.strip_prefix("CAP_").unwrap_or(&upper).to_owned();
        if !allowed.contains(&name.as_str()) {
            return Err(
                AppError::validation("CAPABILITY_NOT_ALLOWED").with_param("capability", name)
            );
        }
        if !clean.contains(&name) {
            clean.push(name);
        }
    }
    Ok(clean)
}

fn extra_host(entry: &str) -> AppResult<String> {
    let invalid = || AppError::validation("EXTRA_HOST_INVALID").with_param("entry", entry);
    let (host, address) = entry.trim().split_once(':').ok_or_else(invalid)?;
    let named = !host.is_empty()
        && host.len() <= MAX_HOST_CHARS
        && host.starts_with(|c: char| c.is_ascii_alphanumeric())
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    let address = address.trim();
    let reachable = address == HOST_GATEWAY || address.parse::<IpAddr>().is_ok();
    if named && reachable {
        Ok(format!("{host}:{address}"))
    } else {
        Err(invalid())
    }
}

pub fn validate_options(options: &ContainerOptions) -> AppResult<ContainerOptions> {
    if options.extra_hosts.len() > MAX_HOSTS {
        return Err(AppError::validation("RUNTIME_TOO_MANY").with_param("max", MAX_HOSTS));
    }
    Ok(ContainerOptions {
        run_init: options.run_init,
        gpus: options.gpus,
        shm_size_mb: limit(options.shm_size_mb, &SHM_SIZE_MB, "shm_size")?,
        nofile_limit: limit(options.nofile_limit, &NOFILE, "nofile")?,
        extra_hosts: options
            .extra_hosts
            .iter()
            .map(|entry| extra_host(entry))
            .collect::<AppResult<_>>()?,
        cap_add: capabilities(&options.cap_add, &GRANTABLE)?,
        cap_drop: capabilities(&options.cap_drop, &DROPPABLE)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(change: impl FnOnce(&mut ContainerOptions)) -> AppResult<ContainerOptions> {
        let mut options = ContainerOptions::default();
        change(&mut options);
        validate_options(&options)
    }

    #[test]
    fn normalizes_capabilities_and_refuses_host_level_ones() -> AppResult<()> {
        let kept = with(|o| o.cap_add = vec!["cap_net_admin".into(), "NET_ADMIN".into()])?;
        assert_eq!(kept.cap_add, ["NET_ADMIN"]);
        for dangerous in [
            "SYS_ADMIN",
            "SYS_MODULE",
            "SYS_RAWIO",
            "ALL",
            "DAC_READ_SEARCH",
        ] {
            assert!(
                with(|o| o.cap_add = vec![dangerous.into()]).is_err(),
                "{dangerous}"
            );
        }
        assert!(with(|o| o.cap_drop = vec!["ALL".into()]).is_ok());
        Ok(())
    }

    #[test]
    fn checks_hosts_and_limits() {
        for good in [
            "db:10.0.0.5",
            "v6.local:::1",
            "host.docker.internal:host-gateway",
        ] {
            assert!(
                with(|o| o.extra_hosts = vec![good.into()]).is_ok(),
                "{good}"
            );
        }
        for bad in ["db", "db:example.com", ":1.1.1.1", "a b:1.1.1.1"] {
            assert!(with(|o| o.extra_hosts = vec![bad.into()]).is_err(), "{bad}");
        }
        assert!(with(|o| o.shm_size_mb = Some(0)).is_err());
        assert!(with(|o| o.nofile_limit = Some(65_536)).is_ok());
    }
}
