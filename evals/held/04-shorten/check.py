import held

HIDDEN = r"""
use shorten::*;
#[test]
fn lsm_any_language() {
    for c in ["x", "✓", "é", "🙂"] {
        let whole = c.repeat(6000);
        assert!(shorten(&whole) == whole, "6,000 of {c} are shown whole");
        let long = "a".to_string() + &c.repeat(6500) + "z";
        let want = format!("a{}\n[… 502 characters left out …]\n{}z", c.repeat(999), c.repeat(4999));
        assert!(shorten(&long) == want, "{c}");
        assert!(shorten(&(whole + "b")).contains("[… 1 characters left out …]"));
    }
    assert_eq!(shorten(""), "");
}
"""


def check(t):
    held.rust(t, HIDDEN)


WRONG = [
    ('no crash, bytes counted', {'src/lib.rs': lambda s: s.replace('&text[..1000]', '&text[..text.floor_char_boundary(1000)]').replace('&text[text.len() - 5000..]', '&text[text.ceil_char_boundary(text.len() - 5000)..]').replace('text.len())\n}', 'text.len() - 6000)\n}')}, None),
    ('only the note', {'src/lib.rs': lambda s: s.replace('text.len())\n}', 'text.len() - SHOWN)\n}')}, None),
]
