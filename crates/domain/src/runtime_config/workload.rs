use std::ops::RangeInclusive;

use ferrodock_core::{AppError, AppResult};
use ferrodock_db::databases::ResourceLimits;
use ferrodock_db::runtime_config::{ContainerOptions, HealthCheckRecord, WorkloadRecord};
use ferrodock_infra::docker::MAX_STOP_GRACE_SECONDS;

use super::options::validate_options;

use crate::resources::{LimitCodes, checked_limits};

const STOP_GRACE: RangeInclusive<u16> = 1..=MAX_STOP_GRACE_SECONDS;
const INTERVAL: RangeInclusive<u16> = 1..=3600;
const TIMEOUT: RangeInclusive<u16> = 1..=600;
const RETRIES: RangeInclusive<u16> = 1..=100;
const START_PERIOD: RangeInclusive<u16> = 0..=3600;
const MAX_PATH_CHARS: usize = 256;
const MAX_COMMAND_CHARS: usize = 512;
const PATH_SYMBOLS: &str = "-._~/%?&=+:,";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthKind {
    Http,
    Command,
}

#[derive(Debug, Clone)]
pub struct HealthCheckInput {
    pub kind: HealthKind,
    pub target: String,
    pub port: Option<u16>,
    pub interval_seconds: u16,
    pub timeout_seconds: u16,
    pub retries: u16,
    pub start_period_seconds: u16,
}

#[derive(Debug, Clone)]
pub struct WorkloadInput {
    pub limits: ResourceLimits,
    pub stop_grace_seconds: u16,
    pub health: Option<HealthCheckInput>,
    pub options: ContainerOptions,
}

fn within(value: u16, range: &RangeInclusive<u16>, field: &'static str) -> AppResult<u16> {
    if range.contains(&value) {
        Ok(value)
    } else {
        Err(AppError::validation("WORKLOAD_VALUE_INVALID")
            .with_param("field", field)
            .with_param("min", *range.start())
            .with_param("max", *range.end()))
    }
}

fn http_path(path: &str) -> AppResult<String> {
    let path = path.trim();
    let valid = path.starts_with('/')
        && path.len() <= MAX_PATH_CHARS
        && path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || PATH_SYMBOLS.contains(c));
    if valid {
        Ok(path.to_owned())
    } else {
        Err(AppError::validation("HEALTH_PATH_INVALID"))
    }
}

fn command(command: &str) -> AppResult<String> {
    let command = command.trim();
    let valid = !command.is_empty()
        && command.len() <= MAX_COMMAND_CHARS
        && !command.chars().any(char::is_control);
    if valid {
        Ok(command.to_owned())
    } else {
        Err(AppError::validation("HEALTH_COMMAND_INVALID"))
    }
}

fn probe(input: &HealthCheckInput) -> AppResult<(String, String, Option<u16>)> {
    match input.kind {
        HealthKind::Http => {
            let port = input
                .port
                .filter(|port| *port > 0)
                .ok_or_else(|| AppError::validation("HEALTH_PORT_REQUIRED"))?;
            Ok(("http".to_owned(), http_path(&input.target)?, Some(port)))
        }
        HealthKind::Command => Ok(("command".to_owned(), command(&input.target)?, None)),
    }
}

fn health(input: &HealthCheckInput) -> AppResult<HealthCheckRecord> {
    let (kind, target, port) = probe(input)?;
    Ok(HealthCheckRecord {
        kind,
        target,
        port,
        interval_seconds: within(input.interval_seconds, &INTERVAL, "interval")?,
        timeout_seconds: within(input.timeout_seconds, &TIMEOUT, "timeout")?,
        retries: within(input.retries, &RETRIES, "retries")?,
        start_period_seconds: within(input.start_period_seconds, &START_PERIOD, "start_period")?,
    })
}

pub fn validate_workload(input: &WorkloadInput) -> AppResult<WorkloadRecord> {
    let codes = LimitCodes {
        memory: "WORKLOAD_MEMORY_INVALID",
        cpu: "WORKLOAD_CPU_INVALID",
    };
    Ok(WorkloadRecord {
        limits: checked_limits(input.limits, codes)?,
        stop_grace_seconds: within(input.stop_grace_seconds, &STOP_GRACE, "stop_grace")?,
        health: input.health.as_ref().map(health).transpose()?,
        options: validate_options(&input.options)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(kind: HealthKind, target: &str, port: Option<u16>) -> WorkloadInput {
        WorkloadInput {
            limits: ResourceLimits {
                memory_mb: Some(512),
                cpu_millis: Some(1000),
            },
            stop_grace_seconds: 30,
            health: Some(HealthCheckInput {
                kind,
                target: target.to_owned(),
                port,
                interval_seconds: 10,
                timeout_seconds: 5,
                retries: 3,
                start_period_seconds: 0,
            }),
            options: ContainerOptions::default(),
        }
    }

    fn rejection(input: &WorkloadInput) -> Option<String> {
        validate_workload(input).err().map(|e| e.code().to_owned())
    }

    #[test]
    fn accepts_http_and_command_probes() -> AppResult<()> {
        let http = validate_workload(&input(HealthKind::Http, " /healthz?ready=1 ", Some(8080)))?;
        let check = http.health.ok_or_else(|| AppError::internal("missing"))?;
        assert_eq!(check.target, "/healthz?ready=1");
        let cmd = validate_workload(&input(HealthKind::Command, "pg_isready -U app", None))?;
        assert_eq!(cmd.health.map(|h| h.port), Some(None));
        Ok(())
    }

    #[test]
    fn rejects_unsafe_paths_commands_and_ranges() {
        let quote = input(HealthKind::Http, "/x';reboot;'", Some(80));
        assert_eq!(rejection(&quote).as_deref(), Some("HEALTH_PATH_INVALID"));
        let no_port = input(HealthKind::Http, "/", None);
        assert_eq!(rejection(&no_port).as_deref(), Some("HEALTH_PORT_REQUIRED"));
        let newline = input(HealthKind::Command, "true\nrm -rf /", None);
        assert_eq!(
            rejection(&newline).as_deref(),
            Some("HEALTH_COMMAND_INVALID")
        );
        let mut quick = input(HealthKind::Command, "true", None);
        quick.stop_grace_seconds = 0;
        assert_eq!(rejection(&quick).as_deref(), Some("WORKLOAD_VALUE_INVALID"));
    }
}
