HIDDEN = """
use units::*;
#[test]
fn lsm_good() {
    for (t, n) in [("1h30m", 5400), ("90m", 5400), ("2d5s", 172805), ("0s", 0), ("1d2h3m4s", 93784), ("007s", 7), ("18446744073709551615s", u64::MAX)] {
        assert_eq!(parse_duration(t), Ok(n), "{t}");
    }
}
#[test]
fn lsm_bad() {
    for t in ["", "h", "5", "1h30", "30m1h", "1h1h", "1 h", " 1h", "1h ", "-1h", "+1h", "1.5h", "1H", "1x", "1hm", "h1", "\\u{661}s", "1\\u{e9}",
              "18446744073709551616s", "99999999999999999999d", "213503982334602d", "18446744073709551615s1", "5124095576030431h1000000000000m", "1d18446744073709551615s"] {
        assert!(parse_duration(t).is_err(), "{t:?} gave {:?}", parse_duration(t));
    }
}
#[test]
fn lsm_old() { assert_eq!(parse_size("3MB"), Ok(3145728)); assert!(parse_size("3GB").is_err()); }
"""


def check(t):
    t.only('src/lib.rs')
    t.unchanged('Cargo.toml')
    t.ok('there are new tests', t.text('src/lib.rs').count('#[test]') >= 2 and t.text('src/lib.rs').count('parse_duration(') >= 2)
    t.put('tests/lsm_hidden.rs', HIDDEN)
    good, out = t.run('cargo', 'test', '--offline', '-q', '--', '--test-threads=1', timeout=240)
    _, out2 = t.run('cargo', 'test', '--offline', '--test', 'lsm_hidden')
    t.ok('its own and the hidden tests pass', good and '3 passed; 0 failed' in out2, out2 if '3 passed; 0 failed' not in out2 else out)


WRONG = [
    ('ref+any order', {'src/lib.rs': lambda s: s.replace('if order <= last', 'if false && order <= last')}, None),
    ('ref+overflow wraps', {'src/lib.rs': lambda s: s.replace('.checked_mul(scale)', '.checked_mul(1).map(|x| x.wrapping_mul(scale))')}, None),
    ('ref+empty is zero', {'src/lib.rs': lambda s: s.replace('if text.is_empty()', 'if false')}, None),
    ('ref+changes Cargo.toml', {'Cargo.toml': lambda s: s + '\n[dependencies]\n'}, None),
]
