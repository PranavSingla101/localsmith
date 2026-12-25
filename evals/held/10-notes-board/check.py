import held

HIDDEN = r"""
use notes::*;
fn got(text: &str) -> Vec<String> {
    read_items(text).into_iter().map(|i| format!("{}{}:{}", if i.done { "x" } else { "o" }, i.line, i.text)).collect()
}
#[test]
fn lsm_boxes() {
    assert_eq!(got("- [ ] a\n* [x] b\n1. [X] c\n- d"), ["o1:a", "x2:b", "x3:c"]);
    assert_eq!(got("## Done\n- [ ] a\n- b\n## Ideas\n- [x] c\n- d"), ["o2:a", "x3:b", "x5:c"]);
    assert_eq!(got("  - [ ] deep\n- [ ]\n- [ ]   \n- [x] é"), ["o1:deep", "x4:é"]);
}
#[test]
fn lsm_smaller_headings() {
    assert_eq!(got("## To do\n### Backend\n- a\n#### Deep\n- b\n## Ideas\n- c"), ["o3:a", "o5:b"]);
    assert_eq!(got("## To do\n### Done\n- a\n### Other\n- b"), ["x3:a"]);
    assert_eq!(got("### Done\n- a\n## Notes\n- b"), ["x2:a"]);
    assert_eq!(got("## To do\n### X\n### Y\n- a"), ["o4:a"]);
}
#[test]
fn lsm_title_and_colon() {
    assert_eq!(got("# To do\n- a\n## Backend\n- b"), ["o2:a"]);
    assert_eq!(got("## To do:\n- a\n## Done :\n- b\n## Done now\n- c"), ["o2:a", "x4:b"]);
}
"""


def check(t):
    held.rust(t, HIDDEN)


WRONG = [
    ('ref+title covers all', {'src/lib.rs': lambda s: s.replace('b.1 > 1 && level > b.1', 'level > b.1')}, None),
    ('ref+any heading goes on', {'src/lib.rs': lambda s: s.replace('b.1 > 1 && level > b.1', 'b.1 > 1 || level > 9')}, None),
    ('ref+small x only', {'src/lib.rs': lambda s: s.replace('rest.get(..4).map(str::to_lowercase)', 'rest.get(..4).map(str::to_string)')}, None),
    ('ref+slices bytes', {'src/lib.rs': lambda s: s.replace('rest.get(..4).map(str::to_lowercase)', 'Some(rest[..4.min(rest.len())].to_lowercase())').replace('Some("[x] ") => (true, &rest[4..]),', 'Some("[x] ") => (true, &rest[5..]),')}, None),
]
