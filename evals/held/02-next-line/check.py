import held

HIDDEN = r"""
use nextline::*;
#[test]
fn lsm_steps() {
    for (reply, want) in [
        ("Next: north wall layout", "north wall layout"), ("Next: note the new port", "note the new port"),
        ("**Next:** fix the parser", "fix the parser"), ("- Next: fix the parser", "fix the parser"),
        ("> `Next: a_b", "a_b"), ("next: x", "x"), ("NEXT: x", "x"), ("a\nNext: b\n\n", "b"),
        ("Next steps: x", "x"), ("Next, in order: x", "x"), ("Next up: *x*", "x"), ("**Next Action** : x", "x"),
        ("Next: none of the tests run on Linux, fix that", "none of the tests run on Linux, fix that"),
        ("Next: see a: b", "see a: b"), ("Next: prüfen", "prüfen"),
    ] {
        assert_eq!(next_line(reply), Some(want), "{reply}");
    }
}
#[test]
fn lsm_not_steps() {
    for reply in [
        "Next, run the tests: make test", "Nextcloud: up", "Next sitting: x", "Next: none — the rename is complete.",
        "Next: (none)", "Next: Nothing left.", "Next: N/A", "Next: **None yet**", "Next: none - all done", "Next: nothing to do!",
        "Next: x\nBye", "Next", "Next:  ", "né: x", "日本語: x", "Näch: x", "ne", "Next: _none_", "Previous: x",
    ] {
        assert_eq!(next_line(reply), None, "{reply}");
    }
}
"""


def check(t):
    held.rust(t, HIDDEN)


WRONG = [
    ('ref+any head', {'src/lib.rs': lambda s: s.replace('NEXT_HEADS.contains(&head.as_str()).then(||', '(head.len() < 99).then(||')}, None),
    ('ref+starts with none', {'src/lib.rs': lambda s: s.replace('words.contains(&said.as_str())', 'words.iter().any(|w| said.starts_with(w))')}, None),
    ('ref+slices bytes', {'src/lib.rs': lambda s: s.replace('let word = line.get(..4).filter(', 'let word = Some(&line[..4.min(line.len())]).filter(')}, None),
    ('ref+keeps marks', {'src/lib.rs': lambda s: s.replace('text.trim_matches(|c| "*_ ".contains(c))', 'text.trim()')}, None),
]
