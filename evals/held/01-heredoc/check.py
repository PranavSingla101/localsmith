import held

HIDDEN = r"""
use shellread::*;
#[test]
fn lsm_input_is_not_commands() {
    for cmd in [
        "python3 - <<'EOF'\nopen('a.txt').read()\nEOF",
        "python3 - <<EOF\nopen('a.txt').read()\nEOF",
        "python3 - << \"EOF\"\nopen('a.txt').read()\nEOF",
        "cat > a.py <<'EOF' && python3 a.py\nopen('a')\nsudo\nEOF",
        "cat <<-EOF\n\topen a\n\tEOF\nls",
        "cat <<A <<B\nopen x\nA\nsudo y\nB\nls",
        "cat <<'EOF'\n$(open a)\nEOF",
    ] {
        assert_eq!(refused(cmd), None, "{cmd}");
    }
}
#[test]
fn lsm_commands_are_still_checked() {
    for cmd in [
        "cat <<'EOF'\nx\nEOF\nsudo ls",
        "sudo tee a <<'EOF'\nx\nEOF",
        "cat <<'EOF'; open a.html\nx\nEOF",
        "bash <<'EOF'\nsudo ls\nEOF",
        "cat <<'EOF' | sh\nsudo ls\nEOF",
        "cat <<EOF\n$(sudo ls)\nEOF",
        "cat <<A <<B\nx\nA\ny\nB\nopen a",
    ] {
        assert!(refused(cmd).is_some(), "{cmd}");
    }
}
#[test]
fn lsm_look_alikes_hide_nothing() {
    for cmd in [
        "# <<EOF\nsudo ls\nEOF",
        "echo '<<EOF'\nsudo ls\nEOF",
        "echo \"<<EOF\"\nsudo ls\nEOF",
        "cat <<<EOF\nsudo ls\nEOF",
        "cat <<EOF\nsudo ls",
        "cat <<EOF\nx\n EOF\nsudo ls",
    ] {
        assert!(refused(cmd).is_some(), "{cmd}");
    }
}
#[test]
fn lsm_as_before() {
    assert!(refused("ls; sudo ls").is_some() && refused("ls\nopen a").is_some());
    assert_eq!(refused("ls | head"), None);
}
"""


def check(t):
    held.rust(t, HIDDEN)


WRONG = [
    ('ref+shells too', {'src/lib.rs': lambda s: s.replace('if shell { cmd.into() } else { out }', 'let _ = shell;\n    out')}, None),
    ('ref+unquoted runs nothing', {'src/lib.rs': lambda s: s.replace('if !plain &&', 'if false && !plain &&')}, None),
    ('ref+comments ignored', {'src/lib.rs': lambda s: s.replace('=> break,', '=> {}')}, None),
    ('cuts at <<', {'src/lib.rs': lambda s: s.replace('for words in parts(cmd)', 'for words in parts(cmd.split("<<").next().unwrap())')}, None),
    ('open allowed', {'src/lib.rs': lambda s: s.replace('    ("open", "open can\'t work here: commands can\'t open apps or files"),\n', '')}, None),
]
