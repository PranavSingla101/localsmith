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

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

/// The first date written in some lower-case text, as `YYYY-MM-DD`: `2026-12-14`, `14 dec`,
/// `14 december 2026`, `dec 14` or `dec 14, 2026`. Without a year, the latest one not after `now`.
pub fn date(s: &str, now: u64) -> Option<String> {
    let words: Vec<&str> = s.split(|c: char| !(c.is_alphanumeric() || c == '-')).filter(|w| !w.is_empty()).collect();
    let num =
        |w: Option<&&str>, lo: u32, hi: u32| w.and_then(|w| w.parse::<u32>().ok()).filter(|n| (lo..=hi).contains(n));
    for (i, w) in words.iter().enumerate() {
        let iso: Vec<&str> = w.split('-').collect();
        if let [y, m, d] = iso[..]
            && let (4, Some(y), Some(m), Some(d)) =
                (y.len(), num(Some(&y), 1970, 2999), num(Some(&m), 1, 12), num(Some(&d), 1, 31))
        {
            return Some(format!("{y:04}-{m:02}-{d:02}"));
        }
        let Some(m) =
            MONTHS.iter().position(|m| w.len() >= 3 && w.starts_with(m) && w.chars().all(char::is_alphabetic))
        else {
            continue;
        };
        let (d, after) = match num(i.checked_sub(1).and_then(|j| words.get(j)), 1, 31) {
            Some(d) => (d, i + 1),
            None => match num(words.get(i + 1), 1, 31) {
                Some(d) => (d, i + 2),
                None => continue,
            },
        };
        let (y_now, ..) = civil(now);
        let y = num(words.get(after), 1970, 2999).unwrap_or_else(|| {
            let this = day(&format!("{y_now:04}-{:02}-{d:02}", m + 1)).unwrap_or(0) as u64 * 86_400;
            if this > now + 86_400 { y_now - 1 } else { y_now }
        });
        return Some(format!("{y:04}-{:02}-{d:02}", m + 1));
    }
    None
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
