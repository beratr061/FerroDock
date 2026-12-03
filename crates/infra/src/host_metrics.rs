use std::path::Path;

use ferrodock_core::AppResult;

use crate::disk::disk_usage;
use crate::ssh::SshHost;

const PROCESSOR_FILE: &str = "/proc/stat";
const MEMORY_FILE: &str = "/proc/meminfo";
const PANEL_HOST_NETWORK_FILE: &str = "/host/net/dev";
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

pub async fn panel_snapshot(data_dir: &Path) -> Option<HostSnapshot> {
    let mut survey = tokio::fs::read_to_string(PROCESSOR_FILE).await.ok()?;
    survey += &tokio::fs::read_to_string(MEMORY_FILE).await.ok()?;
    if let Ok(network) = tokio::fs::read_to_string(PANEL_HOST_NETWORK_FILE).await {
        survey += &network;
    }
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
mod tests {
    use super::*;

    const SURVEY: &str = "cpu  100 10 50 800 40 0 5 5 30 0\ncpu0 50 5 25 400 20 0 2 3 15 0\n\
        intr 12 0 1\nMemTotal:        8000000 kB\nMemFree:          100000 kB\n\
        MemAvailable:    6000000 kB\n\
        Inter-|   Receive                |  Transmit\n\
        \x20face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets\n\
        \x20   lo: 999 1 0 0 0 0 0 0 999 1 0 0 0 0 0 0\n\
        \x20 eth0: 5000 1 0 0 0 0 0 0 700 1 0 0 0 0 0 0\n\
        enp3s0:10 1 0 0 0 0 0 0 20 1 0 0 0 0 0 0\n\
        eth0.100: 4000 1 0 0 0 0 0 0 600 1 0 0 0 0 0 0\n\
        vethab12: 777 1 0 0 0 0 0 0 777 1 0 0 0 0 0 0\n\
        br-1234: 777 1 0 0 0 0 0 0 777 1 0 0 0 0 0 0\n\
        Filesystem     1024-blocks     Used Available Capacity Mounted on\n\
        /dev/sda1         20000000 12000000   6000000      67% /\n";

    #[test]
    fn a_survey_becomes_a_snapshot() {
        let read = snapshot(SURVEY, listed_disk(SURVEY));
        let expected = HostSnapshot {
            processor_busy: 170,
            processor_total: 1010,
            memory: Space {
                used: 2_000_000 * 1024,
                total: 8_000_000 * 1024,
            },
            disk: Space {
                used: 12_000_000 * 1024,
                total: 18_000_000 * 1024,
            },
            traffic: Some(Traffic {
                received: 5010,
                sent: 720,
            }),
        };
        assert_eq!(read, Some(expected));
    }

    #[test]
    fn missing_parts_are_not_invented() {
        let without_network: String = SURVEY
            .lines()
            .filter(|line| !line.contains("eth") && !line.contains("enp"))
            .fold(String::new(), |text, line| text + line + "\n");
        let read = snapshot(&without_network, listed_disk(&without_network));
        assert_eq!(read.map(|read| read.traffic), Some(None));
        assert_eq!(snapshot("", None), None);
        assert_eq!(snapshot("cpu  1 2 3\n", listed_disk(SURVEY)), None);
    }
}
