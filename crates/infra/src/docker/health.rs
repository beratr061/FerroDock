use std::time::Duration;

use bollard::models::HealthConfig;

const START_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealthProbe {
    Http { port: u16, path: String },
    Command(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkloadHealth {
    pub probe: HealthProbe,
    pub interval: Duration,
    pub timeout: Duration,
    pub retries: u16,
    pub start_period: Duration,
}

impl WorkloadHealth {
    pub fn worst_case(&self) -> Duration {
        self.start_period + (self.interval + self.timeout) * u32::from(self.retries)
    }
}

pub(super) fn nanos(duration: Duration) -> i64 {
    i64::try_from(duration.as_nanos()).unwrap_or(i64::MAX)
}

fn probe_command(probe: &HealthProbe, timeout: Duration) -> String {
    match probe {
        HealthProbe::Command(command) => command.clone(),
        HealthProbe::Http { port, path } => {
            let url = format!("http://127.0.0.1:{port}{path}");
            let seconds = timeout.as_secs().max(1);
            format!(
                "curl -fsS -o /dev/null --max-time {seconds} '{url}' || wget -q -O /dev/null -T {seconds} '{url}'"
            )
        }
    }
}

pub(super) fn health_config(health: &WorkloadHealth) -> HealthConfig {
    HealthConfig {
        test: Some(vec![
            "CMD-SHELL".to_owned(),
            probe_command(&health.probe, health.timeout),
        ]),
        interval: Some(nanos(health.interval)),
        timeout: Some(nanos(health.timeout)),
        start_period: Some(nanos(health.start_period)),
        start_interval: Some(nanos(START_INTERVAL)),
        retries: Some(i64::from(health.retries)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http(path: &str) -> WorkloadHealth {
        WorkloadHealth {
            probe: HealthProbe::Http {
                port: 8080,
                path: path.to_owned(),
            },
            interval: Duration::from_secs(10),
            timeout: Duration::from_secs(3),
            retries: 3,
            start_period: Duration::from_secs(20),
        }
    }

    #[test]
    fn builds_http_probe_with_curl_and_wget_fallback() {
        let config = health_config(&http("/health"));
        let test = config.test.unwrap_or_default();
        assert_eq!(test[0], "CMD-SHELL");
        assert!(
            test[1]
                .starts_with("curl -fsS -o /dev/null --max-time 3 'http://127.0.0.1:8080/health'")
        );
        assert!(test[1].contains("|| wget -q -O /dev/null -T 3"));
        assert_eq!(config.retries, Some(3));
    }

    #[test]
    fn estimates_the_longest_wait() {
        assert_eq!(http("/").worst_case(), Duration::from_secs(59));
    }
}
