use std::collections::HashMap;

use ferrodock_db::servers::{ServerNeed, ServerReport};

pub(super) struct Answers<'a>(HashMap<&'a str, &'a str>);

impl<'a> Answers<'a> {
    pub fn parse(output: &'a str) -> Self {
        Self(
            output
                .lines()
                .filter_map(|line| line.split_once('='))
                .map(|(key, value)| (key, value.trim()))
                .collect(),
        )
    }

    pub fn text(&self, key: &str) -> Option<&'a str> {
        self.0.get(key).copied().filter(|value| !value.is_empty())
    }

    pub fn number(&self, key: &str) -> Option<u64> {
        self.text(key)?.parse().ok()
    }

    pub fn has(&self, key: &str) -> bool {
        self.text(key).is_some()
    }

    fn missing(&self, proxy_wanted: bool) -> Vec<ServerNeed> {
        let engine = self.has("docker_version");
        let ports_taken = self.has("web_ports_taken") && !self.has("proxy");
        [
            (
                ServerNeed::Administrator,
                self.has("administrator") || engine,
            ),
            (ServerNeed::Docker, self.has("docker")),
            (ServerNeed::DockerAccess, !self.has("docker") || engine),
            (ServerNeed::Network, !engine || self.has("network")),
            (ServerNeed::Folders, self.has("folders")),
            (
                ServerNeed::Proxy,
                !engine || !proxy_wanted || self.has("proxy"),
            ),
            (ServerNeed::WebPorts, !proxy_wanted || !ports_taken),
        ]
        .into_iter()
        .filter_map(|(need, met)| (!met).then_some(need))
        .collect()
    }

    pub fn report(&self, proxy_wanted: bool) -> ServerReport {
        let number = |key| self.number(key).unwrap_or_default();
        ServerReport {
            os: self.text("os").unwrap_or("Linux").to_owned(),
            arch: self.text("arch").unwrap_or_default().to_owned(),
            cpus: u32::try_from(number("cpus")).unwrap_or_default(),
            memory_mb: number("memory_mb"),
            disk_total_mb: number("disk_total_mb"),
            disk_free_mb: number("disk_free_mb"),
            docker_version: self.text("docker_version").map(str::to_owned),
            missing: self.missing(proxy_wanted),
            setup_output: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const READY: &str = "os=Debian GNU/Linux 12\narch=x86_64\ncpus=4\nmemory_mb=7900\n\
        disk_total_mb=80000\ndisk_free_mb=60000\nadministrator=yes\ndocker=yes\n\
        docker_version=29.8.1\nnetwork=yes\nproxy=yes\nfolders=yes\nweb_ports_taken=yes\n";

    #[test]
    fn a_prepared_server_misses_nothing() {
        let report = Answers::parse(READY).report(true);
        assert_eq!(report.missing, Vec::new());
        assert_eq!(report.docker_version.as_deref(), Some("29.8.1"));
        assert_eq!((report.cpus, report.disk_free_mb), (4, 60_000));
    }

    #[test]
    fn a_bare_server_needs_docker_and_folders() {
        let report = Answers::parse("os=Ubuntu 26.04 LTS\nadministrator=yes\n").report(true);
        assert_eq!(report.missing, [ServerNeed::Docker, ServerNeed::Folders]);
    }

    #[test]
    fn another_web_server_blocks_only_the_proxy() {
        let output = READY.replace("\nproxy=yes", "");
        let answers = Answers::parse(&output);
        assert_eq!(
            answers.report(true).missing,
            [ServerNeed::Proxy, ServerNeed::WebPorts]
        );
        assert_eq!(answers.report(false).missing, Vec::new());
    }
}
