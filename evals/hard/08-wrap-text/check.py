from hard import rust

HIDDEN = r"""
use paper::*;
fn is(text: &str, width: usize, want: &[&str]) {
    assert_eq!(wrap(text, width).unwrap(), want, "{text:?} at {width}");
}
#[test]
fn lsm_words() {
    is("", 5, &[""]);
    is("   ", 2, &[""]);
    is("a cat", 5, &["a cat"]);
    is("a cat", 4, &["a", "cat"]);
    is("the cat sat on the mat", 7, &["the cat", "sat on", "the mat"]);
    is("a    b  ", 9, &["a b"]);
    is("ab cd ", 5, &["ab cd"]);
    is("a b c", 1, &["a", "b", "c"]);
    is("one", usize::MAX, &["one"]);
    is("a\tb c\u{a0}d", 3, &["a\tb", "c\u{a0}d"]);
}
#[test]
fn lsm_lines() {
    is("a\nb", 5, &["a", "b"]);
    is("a\n", 5, &["a", ""]);
    is("\n\n", 5, &["", "", ""]);
    is("a b\n\nc d", 1, &["a", "b", "", "c", "d"]);
    is("a \n  \n b", 4, &["a", "", " b"]);
    is("  one two\nthree", 5, &["  one", "  two", "three"]);
    is("  one two", 9, &["  one two"]);
    is(" ab cd", 3, &[" ab", " cd"]);
    is("     \na", 3, &["", "a"]);
}
#[test]
fn lsm_long() {
    is("abcdefgh", 3, &["abc", "def", "gh"]);
    is("abcdef", 3, &["abc", "def"]);
    is("x abcdefgh y z", 4, &["x", "abcd", "efgh", "y z"]);
    is("x abcdefg y zz", 5, &["x", "abcde", "fg y", "zz"]);
    is("a abc", 3, &["a", "abc"]);
    is("  abcde f", 4, &["  ab", "  cd", "  e", "  f"]);
    is("  abcde f", 5, &["  abc", "  de", "  f"]);
    is("ééé ééééé", 3, &["ééé", "ééé", "éé"]);
    is("日本語 日本", 6, &["日本語 日本"]);
    is("🙂🙂🙂", 2, &["🙂🙂", "🙂"]);
    is("né à", 4, &["né à"]);
}
#[test]
fn lsm_refuses() {
    for (t, w) in [("", 0), ("a", 0), ("  a", 2), ("    a", 2), ("ok\n   a", 3)] {
        assert!(wrap(t, w).is_err(), "{t:?} at {w} gave {:?}", wrap(t, w));
    }
    assert_eq!(centre("ab", 6), "  ab  ");
}
"""


def check(t):
    rust(t, HIDDEN, 'src/lib.rs', 'src/wrap.rs')


WRONG = [
    ('ref+counts bytes', {'src/wrap.rs': lambda s: s.replace('used + 1 + letters.len() <= room', 'used + 1 + word.len() <= room')}, None),
    ('ref+the indent only once', {'src/wrap.rs': lambda s: s.replace('lines.push(format!("{start}{now}"));\n    }', 'lines.push(format!("{}{now}", if lines.is_empty() { &start } else { "" }));\n    }')}, None),
    ('ref+pieces one letter short', {'src/wrap.rs': lambda s: s.replace('letters.chunks(room)', 'letters.chunks(room.saturating_sub(1).max(1))')}, None),
    ('ref+blank lines go', {'src/wrap.rs': lambda s: s.replace('            lines.push(String::new());\n            continue;', '            continue;')}, None),
    ('ref+any white space parts words', {'src/wrap.rs': lambda s: s.replace("line.split(' ').filter(|w| !w.is_empty())", 'line.split_whitespace()')}, None),
]
