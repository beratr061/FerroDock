use std::collections::VecDeque;
use std::time::Duration;

use ferrodock_core::notice::NoticeKind;
use ferrodock_db::monitoring::{MonitoringSettings, Reading};
use ferrodock_infra::host_metrics::HostSnapshot;
use time::OffsetDateTime;

const SUSTAINED_READINGS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strain {
    pub kind: NoticeKind,
    pub percent: u8,
}

#[derive(Debug, Default)]
pub struct Tracker {
    last: Option<(OffsetDateTime, HostSnapshot)>,
    recent: VecDeque<Reading>,
}

fn stored(bytes: u64) -> i64 {
    i64::try_from(bytes).unwrap_or(i64::MAX)
}

fn per_second(after: u64, before: u64, elapsed: Duration) -> Option<i64> {
    let moved = u128::from(after.checked_sub(before)?) * 1000;
    i64::try_from(moved.checked_div(elapsed.as_millis())?).ok()
}

#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn share(part: u64, whole: u64) -> Option<f32> {
    (whole > 0).then(|| (part as f64 / whole as f64 * 100.0) as f32)
}

fn compare(
    (then, before): &(OffsetDateTime, HostSnapshot),
    (now, after): &(OffsetDateTime, HostSnapshot),
) -> Option<Reading> {
    let elapsed = Duration::try_from(*now - *then).ok()?;
    let busy = after.processor_busy.checked_sub(before.processor_busy)?;
    let passed = after.processor_total.checked_sub(before.processor_total)?;
    let traffic = after.traffic.zip(before.traffic);
    Some(Reading {
        taken_at: *now,
        cpu_percent: share(busy, passed)?,
        memory_used: stored(after.memory.used),
        memory_total: stored(after.memory.total),
        disk_used: stored(after.disk.used),
        disk_total: stored(after.disk.total),
        received_per_second: traffic
            .and_then(|(after, before)| per_second(after.received, before.received, elapsed)),
        sent_per_second: traffic
            .and_then(|(after, before)| per_second(after.sent, before.sent, elapsed)),
    })
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole_percent(value: f32) -> u8 {
    value.clamp(0.0, 100.0) as u8
}

fn space_percent(used: i64, total: i64) -> f32 {
    let bytes = |value| u64::try_from(value).unwrap_or_default();
    share(bytes(used), bytes(total)).unwrap_or_default()
}

impl Tracker {
    pub fn observe(&mut self, at: OffsetDateTime, snapshot: HostSnapshot) -> Option<Reading> {
        let current = (at, snapshot);
        let reading = self.last.as_ref().and_then(|last| compare(last, &current));
        self.last = Some(current);
        if let Some(reading) = &reading {
            if self.recent.len() == SUSTAINED_READINGS {
                self.recent.pop_front();
            }
            self.recent.push_back(reading.clone());
        }
        reading
    }

    pub fn strains(&self, limits: &MonitoringSettings) -> Vec<Strain> {
        let Some(latest) = self.recent.back() else {
            return Vec::new();
        };
        let disk = space_percent(latest.disk_used, latest.disk_total);
        [
            (
                NoticeKind::CpuHigh,
                limits.cpu_percent,
                self.sustained(|reading| reading.cpu_percent),
            ),
            (
                NoticeKind::MemoryHigh,
                limits.memory_percent,
                self.sustained(|reading| space_percent(reading.memory_used, reading.memory_total)),
            ),
            (NoticeKind::DiskHigh, limits.disk_percent, Some(disk)),
        ]
        .into_iter()
        .filter_map(|(kind, limit, value)| {
            let percent = whole_percent(value?);
            (percent >= limit?).then_some(Strain { kind, percent })
        })
        .collect()
    }

    fn sustained(&self, measure: impl Fn(&Reading) -> f32) -> Option<f32> {
        if self.recent.len() < SUSTAINED_READINGS {
            return None;
        }
        let count = u8::try_from(self.recent.len()).ok()?;
        Some(self.recent.iter().map(measure).sum::<f32>() / f32::from(count))
    }
}

#[cfg(test)]
mod tests {
    use ferrodock_infra::host_metrics::{Space, Traffic};

    use super::*;

    const LIMITS: MonitoringSettings = MonitoringSettings {
        enabled: true,
        cpu_percent: Some(90),
        memory_percent: Some(90),
        disk_percent: Some(90),
    };

    fn snapshot(minute: u64, busy: u64) -> HostSnapshot {
        HostSnapshot {
            processor_busy: minute * busy,
            processor_total: minute * 100,
            memory: Space {
                used: 50,
                total: 100,
            },
            disk: Space {
                used: 95,
                total: 100,
            },
            traffic: Some(Traffic {
                received: minute * 6000,
                sent: minute * 600,
            }),
        }
    }

    fn after(minutes: i64) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + time::Duration::minutes(minutes)
    }

    #[test]
    fn readings_come_from_the_difference_of_two_snapshots() {
        let mut tracker = Tracker::default();
        assert_eq!(tracker.observe(after(1), snapshot(1, 25)), None);
        let reading = tracker.observe(after(2), snapshot(2, 25));
        let seen = reading.map(|reading| {
            (
                whole_percent(reading.cpu_percent),
                reading.received_per_second,
                reading.sent_per_second,
            )
        });
        assert_eq!(seen, Some((25, Some(100), Some(10))));
        let restarted = tracker.observe(after(3), snapshot(1, 25));
        assert_eq!(restarted, None);
    }

    #[test]
    fn a_busy_processor_counts_only_when_it_stays_busy() {
        let mut tracker = Tracker::default();
        let mut kinds = Vec::new();
        for minute in 1..=6 {
            tracker.observe(after(minute), snapshot(minute.unsigned_abs(), 95));
            kinds = tracker
                .strains(&LIMITS)
                .into_iter()
                .map(|strain| (strain.kind, strain.percent))
                .collect();
            if minute == 5 {
                assert_eq!(kinds, [(NoticeKind::DiskHigh, 95)]);
            }
        }
        assert_eq!(
            kinds,
            [(NoticeKind::CpuHigh, 95), (NoticeKind::DiskHigh, 95)]
        );
        let silent = MonitoringSettings {
            cpu_percent: None,
            disk_percent: None,
            ..LIMITS
        };
        assert_eq!(tracker.strains(&silent).first(), None);
    }
}
