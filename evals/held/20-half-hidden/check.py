import held

HIDDEN = r"""
use hide::*;
fn v(text: &str) -> Vec<String> { let mut all = env_values(text); all.sort(); all }
#[test]
fn lsm_nothing_is_half_hidden() {
    let env = "URL=https://db.local\nFULL_URL=https://db.local/admin?token=abc\nMID=db.local/admin\n";
    let values = env_values(env);
    for secret in ["https://db.local/admin?token=abc", "https://db.local", "db.local/admin"] {
        assert_eq!(hide_values(&format!("<{secret}>"), &values), "<[secret hidden]>");
    }
    let env = "B=longer-secret-1\nA=secret-1\nC=the-longer-secret-1\n";
    assert_eq!(hide_values("the-longer-secret-1 longer-secret-1 secret-1", &env_values(env)), "[secret hidden] [secret hidden] [secret hidden]");
}
#[test]
fn lsm_values() {
    assert_eq!(v("export TOKEN=\"k3y-for-prod\""), ["k3y-for-prod"]);
    assert_eq!(v("  export A = 'some value'  "), ["some value"]);
    assert_eq!(v("A=a=b=c=d=e\r\nB=x\n"), ["a=b=c=d=e"]);
    assert_eq!(v("# OLD=something-else\n  # B=something-else\nnothing here at all"), Vec::<String>::new());
    assert_eq!(v("A=\"'inner-one'\""), ["'inner-one'"], "one pair only");
    assert_eq!(v("A=\"not-closed"), ["\"not-closed"]);
}
#[test]
fn lsm_length_and_repeats() {
    assert_eq!(v("A=\"1234567\"\nB=ééééééé\nC=éééééééé\nD=1234567"), ["éééééééé"]);
    assert_eq!(env_values("A=same-value\nB=other-val1\nC='same-value'").len(), 2);
    assert_eq!(hide_values("same-value", &env_values("")), "same-value");
}
"""


def check(t):
    held.rust(t, HIDDEN)


WRONG = [
    ('ref+not sorted', {'src/lib.rs': lambda s: s.replace('found.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));', 'found.sort();')}, None),
    ('ref+bytes', {'src/lib.rs': lambda s: s.replace('value.chars().count() >= 8', 'value.len() >= 8')}, None),
    ('ref+no export', {'src/lib.rs': lambda s: s.replace('strip_prefix("export ")', 'strip_prefix("exported ")').replace("line.split_once('=')", "line.split_once('=').filter(|(n, _)| !n.starts_with(\"export\"))")}, None),
    ('ref+repeats', {'src/lib.rs': lambda s: s.replace('    found.dedup();\n', '')}, None),
    ('ref+all quotes go', {'src/lib.rs': lambda s: s.replace("inside('\"').or_else(|| inside('\\'')).unwrap_or(value)", "value.trim_matches(['\"', '\\''])")}, None),
]
