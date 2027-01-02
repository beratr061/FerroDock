use std::path::Path;

use ferrodock_core::AppResult;

use crate::disk::disk_usage;
use crate::ssh::SshHost;

const PROCESSOR_FILE: &str = "/proc/stat";
const MEMORY_FILE: &str = "/proc/meminfo";
const PANEL_HOST_INTERFACES: &str = "/host/sys/class/net";
const FORMER_HOST_NETWORK_FILE: &str = "/host/net/dev";
const REMOTE_SURVEY: &str = "cat /proc/stat /proc/meminfo /proc/net/dev; \
    df -Pk /var/lib/docker 2>/dev/null || df -Pk /";
const TIMED_STATES: usize = 8;
const WAITING_STATES: [usize; 2] = [3, 4];
const NETWORK_COLUMNS: usize = 16;
const SENT_COLUMN: usize = 8;
const DISK_COLUMNS: usize = 6;
const VIRTUAL_INTERFACES: &[&str] = &[
    "lo",
    "veth",
    "docker",
    "br-",
    "virbr",
    "cni",
    "flannel",
    "cali",
    "tun",
    "tap",
    "wg",
    "tailscale",
    "bond",
    "team",
    "dummy",
    "ifb",
    "kube",
    "vxlan",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Traffic {
    pub received: u64,
    pub sent: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Space {
    pub used: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostSnapshot {
    pub processor_busy: u64,
    pub processor_total: u64,
    pub memory: Space,
    pub disk: Space,
    pub traffic: Option<Traffic>,
}

fn numbers(text: &str) -> Vec<u64> {
    text.split_whitespace()
        .map_while(|word| word.parse().ok())
        .collect()
}

fn processor(survey: &str) -> Option<(u64, u64)> {
    let line = survey.lines().find_map(|line| line.strip_prefix("cpu "))?;
    let times = numbers(line);
    let counted = times.get(..TIMED_STATES)?;
    let total: u64 = counted.iter().sum();
    let waiting: u64 = WAITING_STATES.iter().map(|state| counted[*state]).sum();
    Some((total - waiting, total))
}

fn kibibytes(survey: &str, label: &str) -> Option<u64> {
    let line = survey.lines().find_map(|line| line.strip_prefix(label))?;
    numbers(line).first().map(|size| size * 1024)
}

fn memory(survey: &str) -> Option<Space> {
    let total = kibibytes(survey, "MemTotal:")?;
    let available = kibibytes(survey, "MemAvailable:")?;
    Some(Space {
        used: total.saturating_sub(available),
        total,
    })
}

fn is_physical(interface: &str) -> bool {
    !interface.contains(['.', '@'])
        && !VIRTUAL_INTERFACES
            .iter()
            .any(|prefix| interface.starts_with(prefix))
}

fn interface_traffic(line: &str) -> Option<Traffic> {
    let (interface, counters) = line.split_once(':')?;
    let counters = numbers(counters);
    if counters.len() != NETWORK_COLUMNS || !is_physical(interface.trim()) {
        return None;
    }
    Some(Traffic {
        received: counters[0],
        sent: counters[SENT_COLUMN],
    })
}

fn traffic(survey: &str) -> Option<Traffic> {
    survey
        .lines()
        .filter_map(interface_traffic)
        .reduce(|sum, next| Traffic {
            received: sum.received + next.received,
            sent: sum.sent + next.sent,
        })
}

fn listed_disk(survey: &str) -> Option<Space> {
    let row = survey.lines().rev().find_map(|line| {
        let words: Vec<&str> = line.split_whitespace().collect();
        (words.len() >= DISK_COLUMNS && words[4].ends_with('%')).then_some(words)
    })?;
    let (used, available): (u64, u64) = (row[2].parse().ok()?, row[3].parse().ok()?);
    Some(Space {
        used: used * 1024,
        total: (used + available) * 1024,
    })
}

fn snapshot(survey: &str, disk: Option<Space>) -> Option<HostSnapshot> {
    let (processor_busy, processor_total) = processor(survey)?;
    Some(HostSnapshot {
        processor_busy,
        processor_total,
        memory: memory(survey)?,
        disk: disk?,
        traffic: traffic(survey),
    })
}

async fn counter(interface: &Path, name: &str) -> Option<u64> {
    let path = interface.join("statistics").join(name);
    let text = tokio::fs::read_to_string(path).await.ok()?;
    text.trim().parse().ok()
}

async fn listed_interfaces(directory: &Path) -> Option<String> {
    let mut entries = tokio::fs::read_dir(directory).await.ok()?;
    let mut survey = String::new();
    while let Ok(Some(entry)) = entries.next_entry().await {
        let interface = entry.path();
        let received = counter(&interface, "rx_bytes").await;
        let sent = counter(&interface, "tx_bytes").await;
        if let (Some(received), Some(sent)) = (received, sent) {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let line = format!("{name}: {received} 0 0 0 0 0 0 0 {sent} 0 0 0 0 0 0 0\n");
            survey.push_str(&line);
        }
    }
    Some(survey)
}

async fn panel_network() -> Option<String> {
    match listed_interfaces(Path::new(PANEL_HOST_INTERFACES)).await {
        Some(survey) => Some(survey),
        None => tokio::fs::read_to_string(FORMER_HOST_NETWORK_FILE)
            .await
            .ok(),
    }
}

pub async fn panel_snapshot(data_dir: &Path) -> Option<HostSnapshot> {
    let mut survey = tokio::fs::read_to_string(PROCESSOR_FILE).await.ok()?;
    survey += &tokio::fs::read_to_string(MEMORY_FILE).await.ok()?;
    survey += &panel_network().await.unwrap_or_default();
    let disk = disk_usage(data_dir).map(|usage| Space {
        used: usage.used_bytes,
        total: usage.used_bytes + usage.available_bytes,
    });
    snapshot(&survey, disk)
}

pub async fn remote_snapshot(host: &SshHost) -> AppResult<Option<HostSnapshot>> {
    let survey = host.run(REMOTE_SURVEY).await?.text();
    Ok(snapshot(&survey, listed_disk(&survey)))
}

#[cfg(test)]
mod tests;
