/// The free time in `day` around the `busy` ranges, which must be in order and apart.
pub fn free_slots(day: (u32, u32), busy: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut free = vec![];
    let mut from = day.0;
    for (start, end) in busy {
        free.push((from, *start));
        from = *end;
    }
    free.push((from, day.1));
    free
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn around_two_meetings() {
        assert_eq!(free_slots((540, 1020), &[(600, 660), (720, 780)]), [(540, 600), (660, 720), (780, 1020)]);
    }
}
