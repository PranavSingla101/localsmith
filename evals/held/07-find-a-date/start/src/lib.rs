//! Dates, without a library. Times are seconds since 1970, UTC.

/// Days since 1970 of an ISO date such as `2024-03-05T10:00:00Z`.
pub fn day(iso: &str) -> Option<i64> {
    let d = iso.get(..10)?;
    let mut it = d.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, dd) = (it.next()??, it.next()??, it.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&dd) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + dd - 1;
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
}

/// A time as `YYYY-MM-DD`.
pub fn iso(t: u64) -> String {
    let (y, m, d) = civil(t);
    format!("{y:04}-{m:02}-{d:02}")
}

/// A time's date, UTC (Howard Hinnant's method; `day` goes the other way).
fn civil(t: u64) -> (u32, u32, u32) {
    let z = t / 86_400 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = (yoe + era * 400) as u32 + u32::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_times_become_dates() {
        assert_eq!(day("1970-01-02"), Some(1));
        assert_eq!(day("2026-12-24T10:00:00Z"), Some(20_811));
        assert_eq!(iso(20_811 * 86_400), "2026-12-24");
    }
}
