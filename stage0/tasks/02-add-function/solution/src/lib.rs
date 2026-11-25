/// Turns text like "10KB" into bytes. Units are B, KB and MB.
pub fn parse_size(text: &str) -> Result<u64, String> {
    let split = text
        .find(|c: char| !c.is_ascii_digit())
        .ok_or_else(|| format!("no unit in {text:?}"))?;
    let (number, unit) = text.split_at(split);
    let number: u64 = number.parse().map_err(|_| format!("no number in {text:?}"))?;
    let scale = match unit {
        "B" => 1,
        "KB" => 1024,
        "MB" => 1024 * 1024,
        _ => return Err(format!("unknown unit {unit:?}")),
    };
    number.checked_mul(scale).ok_or_else(|| format!("{text:?} is too large"))
}

/// Turns text like "1h30m" into seconds. Units are d, h, m and s, in that order.
pub fn parse_duration(text: &str) -> Result<u64, String> {
    if text.is_empty() {
        return Err("no duration".to_string());
    }
    let (mut total, mut last, mut rest) = (0u64, 0, text);
    while !rest.is_empty() {
        let split = rest
            .find(|c: char| !c.is_ascii_digit())
            .ok_or_else(|| format!("no unit in {text:?}"))?;
        let (number, after) = rest.split_at(split);
        let mut left = after.chars();
        let (order, scale) = match left.next() {
            Some('d') => (1, 86400),
            Some('h') => (2, 3600),
            Some('m') => (3, 60),
            Some('s') => (4, 1),
            _ => return Err(format!("unknown unit in {text:?}")),
        };
        if order <= last {
            return Err(format!("units out of order in {text:?}"));
        }
        last = order;
        rest = left.as_str();
        let number: u64 = number.parse().map_err(|_| format!("no number in {text:?}"))?;
        total = number
            .checked_mul(scale)
            .and_then(|x| total.checked_add(x))
            .ok_or_else(|| format!("{text:?} is too large"))?;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(parse_size("10KB"), Ok(10240));
        assert!(parse_size("10").is_err());
        assert!(parse_size("KB").is_err());
    }

    #[test]
    fn durations() {
        assert_eq!(parse_duration("1h30m"), Ok(5400));
        assert!(parse_duration("30m1h").is_err());
    }
}
