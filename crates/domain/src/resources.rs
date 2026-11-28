use std::ops::RangeInclusive;

use ferrodock_core::{AppError, AppResult};
use ferrodock_db::databases::ResourceLimits;

const MEMORY_MB: RangeInclusive<u32> = 64..=1_048_576;
const CPU_MILLIS: RangeInclusive<u32> = 50..=256_000;

#[derive(Debug, Clone, Copy)]
pub struct LimitCodes {
    pub memory: &'static str,
    pub cpu: &'static str,
}

fn outside(range: &RangeInclusive<u32>, code: &'static str) -> AppError {
    AppError::validation(code)
        .with_param("min", *range.start())
        .with_param("max", *range.end())
}

pub fn checked_limits(limits: ResourceLimits, codes: LimitCodes) -> AppResult<ResourceLimits> {
    if limits.memory_mb.is_some_and(|mb| !MEMORY_MB.contains(&mb)) {
        return Err(outside(&MEMORY_MB, codes.memory));
    }
    if limits
        .cpu_millis
        .is_some_and(|millis| !CPU_MILLIS.contains(&millis))
    {
        return Err(outside(&CPU_MILLIS, codes.cpu));
    }
    Ok(limits)
}
