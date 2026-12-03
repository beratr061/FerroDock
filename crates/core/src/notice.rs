use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::Id;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NoticeKind {
    #[serde(rename = "deployment.succeeded")]
    DeploymentSucceeded,
    #[serde(rename = "deployment.failed")]
    DeploymentFailed,
    #[serde(rename = "backup.succeeded")]
    BackupSucceeded,
    #[serde(rename = "backup.failed")]
    BackupFailed,
    #[serde(rename = "backup.missed")]
    BackupMissed,
    #[serde(rename = "task.succeeded")]
    TaskSucceeded,
    #[serde(rename = "task.failed")]
    TaskFailed,
    #[serde(rename = "container.crash_loop")]
    CrashLoop,
    #[serde(rename = "cpu.high")]
    CpuHigh,
    #[serde(rename = "memory.high")]
    MemoryHigh,
    #[serde(rename = "disk.high")]
    DiskHigh,
    #[serde(rename = "cleanup.finished")]
    CleanupFinished,
    #[serde(rename = "server.unreachable")]
    ServerUnreachable,
    #[serde(rename = "update.available")]
    UpdateAvailable,
}

impl NoticeKind {
    pub const ALL: [Self; 14] = [
        Self::DeploymentSucceeded,
        Self::DeploymentFailed,
        Self::BackupSucceeded,
        Self::BackupFailed,
        Self::BackupMissed,
        Self::TaskSucceeded,
        Self::TaskFailed,
        Self::CrashLoop,
        Self::CpuHigh,
        Self::MemoryHigh,
        Self::DiskHigh,
        Self::CleanupFinished,
        Self::ServerUnreachable,
        Self::UpdateAvailable,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::DeploymentSucceeded => "deployment.succeeded",
            Self::DeploymentFailed => "deployment.failed",
            Self::BackupSucceeded => "backup.succeeded",
            Self::BackupFailed => "backup.failed",
            Self::BackupMissed => "backup.missed",
            Self::TaskSucceeded => "task.succeeded",
            Self::TaskFailed => "task.failed",
            Self::CrashLoop => "container.crash_loop",
            Self::CpuHigh => "cpu.high",
            Self::MemoryHigh => "memory.high",
            Self::DiskHigh => "disk.high",
            Self::CleanupFinished => "cleanup.finished",
            Self::ServerUnreachable => "server.unreachable",
            Self::UpdateAvailable => "update.available",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }

    pub fn is_urgent(self) -> bool {
        matches!(
            self,
            Self::DeploymentFailed
                | Self::BackupFailed
                | Self::BackupMissed
                | Self::TaskFailed
                | Self::CrashLoop
                | Self::CpuHigh
                | Self::MemoryHigh
                | Self::DiskHigh
                | Self::ServerUnreachable
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeField {
    Commit,
    Destination,
    ExitCode,
    LastSuccess,
    Reclaimed,
    Restarts,
    Size,
    Usage,
    Version,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Throttle {
    pub key: String,
    pub every: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notice {
    pub kind: NoticeKind,
    pub organization_id: Option<Id>,
    pub subject: String,
    pub error_code: Option<String>,
    pub details: Vec<(NoticeField, String)>,
    pub path: Option<String>,
    pub throttle: Option<Throttle>,
}

impl Notice {
    pub fn new(kind: NoticeKind, organization_id: Option<Id>, subject: impl Into<String>) -> Self {
        Self {
            kind,
            organization_id,
            subject: subject.into(),
            error_code: None,
            details: Vec::new(),
            path: None,
            throttle: None,
        }
    }

    #[must_use]
    pub fn error(mut self, code: Option<String>) -> Self {
        self.error_code = code;
        self
    }

    #[must_use]
    pub fn detail(mut self, field: NoticeField, value: impl Into<String>) -> Self {
        self.details.push((field, value.into()));
        self
    }

    #[must_use]
    pub fn link(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    #[must_use]
    pub fn at_most_every(mut self, every: Duration, key: impl Into<String>) -> Self {
        self.throttle = Some(Throttle {
            key: key.into(),
            every,
        });
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_their_serialized_form() {
        for kind in NoticeKind::ALL {
            assert_eq!(serde_json::json!(kind), kind.as_str());
            assert_eq!(NoticeKind::parse(kind.as_str()), Some(kind));
        }
        assert_eq!(NoticeKind::parse("other"), None);
    }
}
