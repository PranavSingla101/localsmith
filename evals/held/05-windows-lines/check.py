import held

HIDDEN = r"""
use edit::*;
fn r(text: &str, old: &str, new: &str) -> Result<String, String> {
    replace(text.as_bytes(), old, new).map(|b| String::from_utf8(b).unwrap())
}
#[test]
fn lsm_windows() {
    assert_eq!(r("a\r\nb\r\nc\r\n", "a\nb", "x\ny\nz").unwrap(), "x\r\ny\r\nz\r\nc\r\n");
    assert_eq!(r("a\r\nb\r\nc\r\n", "a\r\nb", "x\r\ny").unwrap(), "x\r\ny\r\nc\r\n");
    assert_eq!(r("a\r\nb\r\n", "b", "x\ny").unwrap(), "a\r\nx\r\ny\r\n");
    assert_eq!(r("a\r\nb", "b", "x\ny").unwrap(), "a\r\nx\r\ny");
}
#[test]
fn lsm_plain() {
    assert_eq!(r("a\nb\n", "a\nb", "x\ny").unwrap(), "x\ny\n");
    assert_eq!(r("a\nb", "b", "x\ny").unwrap(), "a\nx\ny");
    assert_eq!(r("ab", "b", "x\ny").unwrap(), "ax\ny");
    assert_eq!(r("é a", "a", "ü").unwrap(), "é ü");
}
#[test]
fn lsm_mixed() {
    assert_eq!(r("a\nb\r\nc\r\nd\n", "b\nc", "x\ny").unwrap(), "a\nx\r\ny\r\nd\n");
    assert_eq!(r("a\r\nb\nc\r\n", "b", "x\ny").unwrap(), "a\r\nx\ny\nc\r\n");
    assert_eq!(r("a\nb\r\n", "b", "x\ny").unwrap(), "a\nx\r\ny\r\n");
}
#[test]
fn lsm_once() {
    assert!(r("a\r\nb\r\na\r\nb\r\n", "a\nb", "x").unwrap_err().contains("2 times"));
    assert!(r("a\nb\na\r\nb\r\n", "a\nb", "x").is_err(), "the same lines twice, with different endings");
    assert!(r("a", "b", "x").is_err() && r("a", "", "x").is_err());
    assert!(replace(&[255, 97], "a", "b").is_err());
}
"""


def check(t):
    held.rust(t, HIDDEN)


WRONG = [
    ('whole file made plain', {'src/lib.rs': lambda s: s.replace('    match text.matches(old)', '    let text = &text.replace("\\r\\n", "\\n");\n    match text.matches(old)')}, None),
    ('any Windows line decides', {'src/lib.rs': lambda s: s.replace('    match text.matches(old)', '    let w = |s: &str| if text.contains("\\r\\n") { s.replace("\\r\\n", "\\n").replace(\'\\n\', "\\r\\n") } else { s.to_string() };\n    let (old, new) = (&w(old)[..], &w(new)[..]);\n    match text.matches(old)')}, None),
    ('ref+never looks back', {'src/lib.rs': lambda s: s.replace("first.or_else(|| text[..at].rfind('\\n'))", 'first')}, None),
]
