import held

HIDDEN = r"""
use dates::*;
const NOW: u64 = 1_797_200_000; // 2026-12-13, 22:13 UTC
#[test]
fn lsm_forms() {
    for (t, want) in [
        ("2026-12-14", "2026-12-14"), ("done 14 dec", "2026-12-14"), ("14 december 2025.", "2025-12-14"), ("dec 14", "2026-12-14"),
        ("dec 14, 2024", "2024-12-14"), ("sept 3: x", "2026-09-03"), ("(1970-01-31)", "1970-01-31"), ("due 3 mar or 2 jan", "2026-03-03"),
        ("31 feb", "2026-02-31"), ("10 may 12", "2026-05-10"), ("step 45, may 7", "2026-05-07"), ("5 jun 99", "2026-06-05"),
        ("version 2 on 2026-01-02", "2026-01-02"), ("été 5 jul", "2026-07-05"), ("in may we met on 6 june", "2026-06-06"),
    ] {
        assert_eq!(date(t, NOW).as_deref(), Some(want), "{t}");
    }
}
#[test]
fn lsm_the_year() {
    assert_eq!(date("13 dec", NOW).as_deref(), Some("2026-12-13"));
    assert_eq!(date("14 dec", NOW).as_deref(), Some("2026-12-14"), "tomorrow");
    assert_eq!(date("15 dec", NOW).as_deref(), Some("2025-12-15"));
    assert_eq!(date("31 dec", 1_798_848_000).as_deref(), Some("2026-12-31"), "on 2 Jan 2027");
    assert_eq!(date("15 dec 2099", NOW).as_deref(), Some("2099-12-15"));
}
#[test]
fn lsm_none() {
    for t in ["", "dec", "may be", "2026-13-01", "2026-1", "26-12-14", "32 dec", "0 dec", "14", "-", "ß 9999999999999 jan", "日本 14", "2026-12-14x"] {
        assert_eq!(date(t, NOW), None, "{t}");
    }
}
"""


def check(t):
    held.rust(t, HIDDEN)


WRONG = [
    ('ref+always this year', {'src/lib.rs': lambda s: s.replace('if this > now + 86_400 { y_now - 1 } else { y_now }', '{ let _ = this; y_now }')}, None),
    ('ref+tomorrow is last year', {'src/lib.rs': lambda s: s.replace('now + 86_400', 'now')}, None),
    ('ref+day after first', {'src/lib.rs': lambda s: s.replace('i.checked_sub(1).and_then(|j| words.get(j))', 'words.get(i + 1)').replace('None => match num(words.get(i + 1), 1, 31)', 'None => match num(i.checked_sub(1).and_then(|j| words.get(j)), 1, 31)')}, None),
    ('ref+gives up on a bare month', {'src/lib.rs': lambda s: s.replace('                Some(d) => (d, i + 2),\n                None => continue,', '                Some(d) => (d, i + 2),\n                None => return None,')}, None),
]
