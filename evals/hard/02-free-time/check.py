from hard import rust

HIDDEN = r"""
use calendar::*;
fn is(day: (u32, u32), busy: &[(u32, u32)], gap: u32, at_least: u32, want: &[(u32, u32)]) {
    assert_eq!(free_slots(day, busy, gap, at_least).unwrap(), want, "{day:?} {busy:?} {gap} {at_least}");
}
#[test]
fn lsm_messy() {
    let day = (540, 1020);
    is(day, &[], 15, 0, &[(540, 1020)]);
    is(day, &[(720, 780), (600, 660)], 0, 0, &[(540, 600), (660, 720), (780, 1020)]);
    is(day, &[(600, 900), (650, 700)], 0, 0, &[(540, 600), (900, 1020)]);
    is(day, &[(600, 660), (660, 700), (600, 660)], 0, 0, &[(540, 600), (700, 1020)]);
    is(day, &[(0, 600), (1000, 1200)], 0, 0, &[(600, 1000)]);
    is(day, &[(0, 100), (1100, 1200)], 0, 0, &[(540, 1020)]);
    is(day, &[(0, 2000)], 0, 0, &[]);
    is(day, &[(540, 1020)], 0, 0, &[]);
    is((600, 600), &[], 0, 0, &[]);
    is(day, &[(700, 700)], 30, 0, &[(540, 1020)]);
}
#[test]
fn lsm_gaps() {
    let day = (540, 1020);
    is(day, &[(600, 660)], 15, 0, &[(540, 585), (675, 1020)]);
    is(day, &[(500, 535), (1030, 1040)], 15, 0, &[(550, 1015)]);
    is(day, &[(600, 660), (680, 700)], 10, 0, &[(540, 590), (710, 1020)]);
    is(day, &[(600, 660), (690, 700)], 10, 10, &[(540, 590), (670, 680), (710, 1020)]);
    is(day, &[(600, 660), (690, 700)], 10, 11, &[(540, 590), (710, 1020)]);
    is(day, &[(5, 10)], 20, 0, &[(540, 1020)]);
    is((0, 100), &[(5, 10)], 20, 0, &[(30, 100)]);
}
#[test]
fn lsm_edges() {
    let m = u32::MAX;
    is((0, m), &[(m - 5, m)], 3, 0, &[(0, m - 8)]);
    is((0, m), &[(10, 20)], m, 0, &[]);
    is((0, m), &[], m, m, &[(0, m)]);
    is((1, m), &[], 0, m, &[]);
    for (day, busy) in [((10, 5), vec![]), ((0, 100), vec![(20, 10)]), ((0, 100), vec![(1, 2), (300, 200)])] {
        assert!(free_slots(day, &busy, 0, 0).is_err(), "{day:?} {busy:?}");
    }
    assert_eq!(clock(545), "09:05");
}
"""


def check(t):
    rust(t, HIDDEN, 'src/lib.rs', 'src/free.rs')


WRONG = [
    ('ref+one inside another', {'src/free.rs': lambda s: s.replace('from = from.max(end);', 'from = end;')}, None),
    ('ref+empty ranges count', {'src/free.rs': lambda s: s.replace('start != end', 'true')}, None),
    ('ref+only ranges in the day', {'src/free.rs': lambda s: s.replace('start != end', 'start != end && *end > day.0 && *start < day.1')}, None),
    ('ref+wraps', {'src/free.rs': lambda s: s.replace('end.saturating_add(gap)', 'end.wrapping_add(gap)')}, None),
    ('ref+a slot of nothing', {'src/free.rs': lambda s: s.replace('start > from && start - from', 'start >= from && start - from')}, None),
]
