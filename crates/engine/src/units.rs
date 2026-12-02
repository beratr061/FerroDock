const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
const STEP: i64 = 1024;

pub fn readable_size(bytes: i64) -> String {
    let mut whole = bytes.max(0);
    let mut tenths = 0;
    let mut unit = 0;
    while whole >= STEP && unit + 1 < UNITS.len() {
        tenths = (whole % STEP) * 10 / STEP;
        whole /= STEP;
        unit += 1;
    }
    if unit == 0 || whole >= 100 {
        format!("{whole} {}", UNITS[unit])
    } else {
        format!("{whole}.{tenths} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::readable_size;

    #[test]
    fn picks_a_fitting_unit() {
        assert_eq!(readable_size(0), "0 B");
        assert_eq!(readable_size(1536), "1.5 KB");
        assert_eq!(readable_size(300 * 1024 * 1024), "300 MB");
        assert_eq!(readable_size(5 * 1024 * 1024 * 1024), "5.0 GB");
    }
}
