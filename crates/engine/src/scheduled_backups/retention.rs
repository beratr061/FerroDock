use ferrodock_db::backups::{PolicyRecord, RunRecord};
use time::{Duration, OffsetDateTime};

const MEGABYTE: i64 = 1024 * 1024;

pub(super) fn stale(
    policy: &PolicyRecord,
    now: OffsetDateTime,
    newest_size: i64,
    older_newest_first: Vec<RunRecord>,
) -> Vec<RunRecord> {
    let oldest_kept = policy
        .limits
        .keep_days
        .map(|days| now - Duration::days(i64::from(days)));
    let budget = policy
        .limits
        .max_total_mb
        .map(|size| i64::from(size) * MEGABYTE);
    let mut total = newest_size;
    let mut kept = 1;
    older_newest_first
        .into_iter()
        .filter(|run| {
            kept += 1;
            total = total.saturating_add(run.size_bytes.unwrap_or(0));
            let too_many = kept > policy.retention;
            let too_old = oldest_kept.is_some_and(|limit| run.created_at < limit);
            let too_big = budget.is_some_and(|limit| total > limit);
            too_many || too_old || too_big
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use ferrodock_core::Id;
    use ferrodock_db::backups::{BackupTarget, RetentionLimits};
    use time::macros::datetime;

    use super::*;

    const NOW: OffsetDateTime = datetime!(2026-01-31 00:00 UTC);

    fn removed(limits: RetentionLimits, retention: u16) -> Vec<i64> {
        let target = BackupTarget::Database(Id::new());
        let policy = PolicyRecord {
            target: target.clone(),
            destination_id: Id::new(),
            schedule: "@daily".to_owned(),
            retention,
            limits,
            enabled: true,
            next_run_at: NOW,
        };
        let older = (1..=5)
            .map(|days| RunRecord {
                id: Id::new(),
                target: target.clone(),
                destination_id: Some(policy.destination_id),
                operation: "backup".to_owned(),
                trigger: "schedule".to_owned(),
                source_run_id: None,
                status: "succeeded".to_owned(),
                object_key: Some("key".to_owned()),
                size_bytes: Some(10 * MEGABYTE),
                error_code: None,
                created_at: NOW - Duration::days(days),
                finished_at: None,
            })
            .collect();
        stale(&policy, NOW, 10 * MEGABYTE, older)
            .iter()
            .map(|run| (NOW - run.created_at).whole_days())
            .collect()
    }

    #[test]
    fn the_strictest_limit_wins() {
        let none = RetentionLimits::default();
        assert_eq!(removed(none, 10), Vec::<i64>::new());
        assert_eq!(removed(none, 3), [3, 4, 5]);
        let days = RetentionLimits {
            keep_days: Some(3),
            max_total_mb: None,
        };
        assert_eq!(removed(days, 10), [4, 5]);
        let size = RetentionLimits {
            keep_days: None,
            max_total_mb: Some(25),
        };
        assert_eq!(removed(size, 10), [2, 3, 4, 5]);
        let tiny = RetentionLimits {
            keep_days: None,
            max_total_mb: Some(1),
        };
        assert_eq!(removed(tiny, 10), [1, 2, 3, 4, 5]);
    }
}
