from hard import rust

HIDDEN = r"""
use fields::*;
#[test]
fn lsm_reads() {
    let ok = |l: &str, s: char, want: &[&str]| assert_eq!(split_fields(l, s).unwrap(), want, "{l:?}");
    ok("", ',', &[""]);
    ok(",", ',', &["", ""]);
    ok("a,b,", ',', &["a", "b", ""]);
    ok(" a , b ", ',', &[" a ", " b "]);
    ok("\"\"", ',', &[""]);
    ok("\"\",\"\"", ',', &["", ""]);
    ok("\"\"\"\"", ',', &["\""]);
    ok("\"a,b\",c", ',', &["a,b", "c"]);
    ok("\"a\nb\",c", ',', &["a\nb", "c"]);
    ok("\"a\",", ',', &["a", ""]);
    ok("\"say \"\"hi\"\"\";x", ';', &["say \"hi\"", "x"]);
    ok("é→\"ü→\"→日", '→', &["é", "ü→", "日"]);
    ok("a b", ' ', &["a", "b"]);
    ok("a,b", ';', &["a,b"]);
}
#[test]
fn lsm_refuses() {
    for l in ["\"", "\"a", "\"a\"\"", "a\"b", "a\"", " \"a\"", "\"a\"b", "\"a\" ,b", "x,\"a", "\"é\"é"] {
        assert!(split_fields(l, ',').is_err(), "{l:?} gave {:?}", split_fields(l, ','));
    }
    for s in ['"', '\n', '\r'] {
        assert!(split_fields("a", s).is_err() && join_fields(&["a"], s).is_err(), "{s:?}");
    }
    assert!(join_fields(&[], ',').is_err());
}
#[test]
fn lsm_writes() {
    let is = |f: &[&str], s: char, want: &str| assert_eq!(join_fields(f, s).unwrap(), want);
    is(&["a", "b c", ""], ',', "a,b c,");
    is(&["a,b", "c"], ',', "\"a,b\",c");
    is(&["a,b", "c"], ';', "a,b;c");
    is(&["\""], ',', "\"\"\"\"");
    is(&["a\rb", "a\nb", " x "], ',', "\"a\rb\",\"a\nb\", x ");
    is(&[""], ',', "");
    let words = ["", "a", "\"", "\"\"", ",", "é", "\n", "\r\n", " ", "→", "a\"b,c", ";"];
    for s in [',', ';', '→', ' ', '\t', 'a'] {
        for x in words { for y in words {
            let line = join_fields(&[x, y], s).unwrap();
            assert_eq!(split_fields(&line, s).unwrap(), [x, y], "{line:?}");
        } }
    }
}
"""


def check(t):
    rust(t, HIDDEN, 'src/lib.rs')


WRONG = [
    ('ref+text after a quote is kept', {'src/lib.rs': lambda s: s.replace('return Err("text after a closing quote".into());', 'while let Some(c) = chars.next_if(|c| *c != sep) { field.push(c); }')}, None),
    ('ref+a stray quote is kept', {'src/lib.rs': lambda s: s.replace('if c == \'"\' {', 'if false {')}, None),
    ('ref+line breaks not quoted', {'src/lib.rs': lambda s: s.replace("[sep, '\"', '\\n', '\\r']", "[sep, '\"']")}, None),
    ('ref+always comma', {'src/lib.rs': lambda s: s.replace("f.contains([sep,", "f.contains([',',")}, None),
    ('ref+any separator', {'src/lib.rs': lambda s: s.replace("'\"' | '\\n' | '\\r' => Err", "'\\0' => Err")}, None),
]
