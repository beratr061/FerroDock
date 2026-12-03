use std::collections::HashMap;

use bollard::models::{
    ContainerCpuStats, ContainerMemoryStats, ContainerNetworkStats, ContainerStatsResponse,
};
use bollard::query_parameters::StatsOptionsBuilder;
use futures_util::{StreamExt, stream};
use serde::Serialize;

use super::DockerEngine;

const PARALLEL_READS: usize = 32;
const RECLAIMABLE_CACHE: [&str; 2] = ["inactive_file", "total_inactive_file"];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ContainerStats {
    pub id: String,
    pub name: String,
    pub cpu_percent: f64,
    pub memory_bytes: u64,
    pub memory_limit_bytes: u64,
    pub received_bytes: u64,
    pub sent_bytes: u64,
}

fn total_usage(stats: &ContainerCpuStats) -> Option<u64> {
    stats.cpu_usage.as_ref()?.total_usage
}

#[allow(clippy::cast_precision_loss)]
fn cpu_percent(now: &ContainerCpuStats, before: &ContainerCpuStats) -> Option<f64> {
    let used = total_usage(now)?.checked_sub(total_usage(before)?)?;
    let elapsed = now
        .system_cpu_usage?
        .checked_sub(before.system_cpu_usage?)?;
    if elapsed == 0 {
        return None;
    }
    let cores = f64::from(now.online_cpus.unwrap_or(1));
    Some(used as f64 / elapsed as f64 * cores * 100.0)
}

fn memory_in_use(stats: &ContainerMemoryStats) -> u64 {
    let cache = stats.stats.as_ref().and_then(|details| {
        RECLAIMABLE_CACHE
            .iter()
            .find_map(|name| details.get(*name).copied())
    });
    stats
        .usage
        .unwrap_or_default()
        .saturating_sub(cache.unwrap_or_default())
}

fn transferred(
    networks: &HashMap<String, ContainerNetworkStats>,
    counter: fn(&ContainerNetworkStats) -> Option<u64>,
) -> u64 {
    networks.values().filter_map(counter).sum()
}

fn summarize(id: String, name: String, stats: &ContainerStatsResponse) -> ContainerStats {
    let memory = stats.memory_stats.clone().unwrap_or_default();
    let networks = stats.networks.clone().unwrap_or_default();
    let cpu = stats.cpu_stats.as_ref().zip(stats.precpu_stats.as_ref());
    ContainerStats {
        id,
        name,
        cpu_percent: cpu
            .and_then(|(now, before)| cpu_percent(now, before))
            .unwrap_or_default(),
        memory_bytes: memory_in_use(&memory),
        memory_limit_bytes: memory.limit.unwrap_or_default(),
        received_bytes: transferred(&networks, |network| network.rx_bytes),
        sent_bytes: transferred(&networks, |network| network.tx_bytes),
    }
}

impl DockerEngine {
    pub async fn container_stats(
        &self,
        containers: impl IntoIterator<Item = (String, String)>,
    ) -> Vec<ContainerStats> {
        let reads = containers
            .into_iter()
            .map(|(id, name)| self.single_stats(id, name));
        let mut found: Vec<ContainerStats> = stream::iter(reads)
            .buffer_unordered(PARALLEL_READS)
            .filter_map(std::future::ready)
            .collect()
            .await;
        found.sort_by(|a, b| a.name.cmp(&b.name));
        found
    }

    async fn single_stats(&self, id: String, name: String) -> Option<ContainerStats> {
        let options = StatsOptionsBuilder::new().stream(false).build();
        let stats = self.client.stats(&id, Some(options)).next().await?.ok()?;
        Some(summarize(id, name, &stats))
    }
}

#[cfg(test)]
mod tests {
    use bollard::models::ContainerCpuUsage;

    use super::*;

    fn processor(used: u64, system: u64) -> ContainerCpuStats {
        ContainerCpuStats {
            cpu_usage: Some(ContainerCpuUsage {
                total_usage: Some(used),
                ..ContainerCpuUsage::default()
            }),
            system_cpu_usage: Some(system),
            online_cpus: Some(4),
            ..ContainerCpuStats::default()
        }
    }

    #[test]
    fn processor_use_counts_one_core_as_a_hundred() {
        let busy = cpu_percent(&processor(300, 2000), &processor(100, 1000));
        assert_eq!(busy, Some(80.0));
        assert_eq!(cpu_percent(&processor(1, 5), &processor(1, 5)), None);
        assert_eq!(cpu_percent(&processor(1, 9), &processor(2, 5)), None);
    }

    #[test]
    fn reclaimable_cache_is_not_memory_in_use() {
        let stats = |key: &str| ContainerMemoryStats {
            usage: Some(1000),
            stats: Some(HashMap::from([(key.to_owned(), 300)])),
            ..ContainerMemoryStats::default()
        };
        assert_eq!(memory_in_use(&stats("inactive_file")), 700);
        assert_eq!(memory_in_use(&stats("total_inactive_file")), 700);
        assert_eq!(memory_in_use(&stats("other")), 1000);
    }
}
