import held

HIDDEN = r"""
use changes::*;
fn v(names: &[&str]) -> Vec<String> { names.iter().map(|n| n.to_string()).collect() }
#[test]
fn lsm_cargo() {
    let files = v(&["target/CACHEDIR.TAG", "src/a.rs", "a/target/CACHEDIR.TAG", "b/target/x.rs"]);
    let changed = v(&["target/debug/a", "target/debug/b", "src/a.rs", "a/target/x", "b/target/x.rs"]);
    assert_eq!(fold(&changed, &files), v(&["src/a.rs", "b/target/x.rs", "a/target/ (1 file)", "target/ (2 files)"]));
}
#[test]
fn lsm_source_folder() {
    let files = v(&["src/target/mod.rs", "src/target/deep/CACHEDIR.TAG", "mytarget/CACHEDIR.TAG", "CACHEDIR.TAG"]);
    let changed = v(&["src/target/mod.rs", "target/gone.rs", "mytarget/x", "target"]);
    assert_eq!(fold(&changed, &files), changed);
}
#[test]
fn lsm_others() {
    let changed = v(&["node_modules/a/b.js", "node_modules/c.js", "x/__pycache__/a.pyc", ".venv/target/a", "a.txt"]);
    let want = v(&["a.txt", ".venv/ (1 file)", "node_modules/ (2 files)", "x/__pycache__/ (1 file)"]);
    assert_eq!(fold(&changed, &[]), want);
    assert_eq!(fold(&[], &v(&["target/CACHEDIR.TAG"])), Vec::<String>::new());
    // Inside a source folder called target, a build folder still counts.
    assert_eq!(fold(&v(&["target/node_modules/a"]), &v(&["target/a.rs"])), v(&["target/node_modules/ (1 file)"]));
}
"""


def check(t):
    held.rust(t, HIDDEN)


WRONG = [
    ('ref+any target if one is', {'src/lib.rs': lambda s: s.replace('cargo.contains(&&name[..=end])', '!cargo.is_empty()')}, None),
    ('ref+tag anywhere below', {'src/lib.rs': lambda s: s.replace('n.strip_suffix(CARGO)', 'n.strip_suffix("CACHEDIR.TAG")').replace('cargo.contains(&&name[..=end])', 'cargo.iter().any(|c| c.starts_with(&name[..=end]))')}, None),
    ('ref+ends with target', {'src/lib.rs': lambda s: s.replace("before.is_empty() || before.ends_with('/')", 'true').replace('folder == "target" &&', 'folder.ends_with("target") &&')}, None),
    ('never', {'src/lib.rs': lambda s: s.replace(', "target"]', ']').replace('changed: &[String]) ->', 'changed: &[String], _files: &[String]) ->').replace(']))', ']), &[])')}, None),
]
