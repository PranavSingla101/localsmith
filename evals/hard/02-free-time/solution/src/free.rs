/// The free time in `day` around the `busy` ranges, keeping `gap` minutes clear on both sides of
/// each. Only slots of `at_least` minutes.
pub fn free_slots(day: (u32, u32), busy: &[(u32, u32)], gap: u32, at_least: u32) -> Result<Vec<(u32, u32)>, String> {
    for (start, end) in busy.iter().chain([&day]) {
        if end < start {
            return Err(format!("{start} to {end} ends before it starts"));
        }
    }
    let mut taken: Vec<(u32, u32)> = busy
        .iter()
        .filter(|(start, end)| start != end)
        .map(|(start, end)| (start.saturating_sub(gap), end.saturating_add(gap)))
        .collect();
    taken.sort();
    let mut free = vec![];
    let mut from = day.0;
    for (start, end) in taken.into_iter().chain([(day.1, day.1)]) {
        let start = start.min(day.1);
        if start > from && start - from >= at_least {
            free.push((from, start));
        }
        from = from.max(end);
    }
    Ok(free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn around_two_meetings() {
        assert_eq!(free_slots((540, 1020), &[(600, 660), (720, 780)], 0, 0).unwrap(), [(540, 600), (660, 720), (780, 1020)]);
    }

    #[test]
    fn any_order_and_a_gap() {
        assert_eq!(free_slots((540, 1020), &[(720, 780), (600, 660)], 10, 60).unwrap(), [(790, 1020)]);
        assert!(free_slots((540, 500), &[], 0, 0).is_err());
    }
}
