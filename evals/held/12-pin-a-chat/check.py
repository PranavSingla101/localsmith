import held

HIDDEN = r"""
use asks::{db::Db, handle, proto};
fn three() -> Db {
    let mut db = Db::default();
    ["a", "b", "c"].iter().for_each(|t| { db.add(t); });
    db
}
#[test]
fn lsm_pins() {
    let mut db = three();
    assert_eq!(handle(&mut db, "chat.list"), "ok 3:c, 2:b, 1:a");
    assert_eq!(handle(&mut db, "chat.pin 1 on"), "ok");
    assert_eq!(handle(&mut db, "chat.pin 2 on"), "ok");
    assert_eq!(handle(&mut db, "chat.list"), "ok 2*:b, 1*:a, 3:c");
    assert_eq!(handle(&mut db, "chat.rename 1 z"), "ok");
    assert_eq!(handle(&mut db, "chat.pin 2 off"), "ok");
    assert_eq!(handle(&mut db, "chat.list"), "ok 1*:z, 3:c, 2:b");
    assert_eq!(db.log, ["chat.pin 1", "chat.pin 2", "chat.rename 1", "chat.pin 2"]);
}
#[test]
fn lsm_no_change_no_log() {
    let mut db = three();
    assert_eq!(handle(&mut db, "chat.pin 1 off"), "ok");
    handle(&mut db, "chat.pin 1 on");
    assert_eq!(handle(&mut db, "chat.pin 1 on"), "ok");
    assert_eq!(db.log, ["chat.pin 1"]);
}
#[test]
fn lsm_errors() {
    let mut db = three();
    for line in ["chat.pin", "chat.pin 1", "chat.pin x on", "chat.pin 1 yes", "chat.pin 1 on now", "chat.pin 1 ON", "chat.pin 1  on", "chat.pin 9 yes"] {
        assert_eq!(handle(&mut db, line), "bad_fields", "{line}");
    }
    assert_eq!(handle(&mut db, "chat.pin 9 on"), "no_chat");
    assert_eq!(handle(&mut db, "chat.pin 9 off"), "no_chat");
    assert!(db.log.is_empty() && handle(&mut db, "chat.list") == "ok 3:c, 2:b, 1:a");
    assert_eq!(proto::NAMES.to_vec(), ["chat.delete", "chat.list", "chat.pin", "chat.rename"]);
}
"""


def check(t):
    held.rust(t, HIDDEN, ('README.md', 'src/lib.rs', 'src/proto.rs', 'src/db.rs'))
    t.ok('there is a test for it', 'chat.pin' in ''.join(t.text(p) for p in t.after if p.startswith('tests/')) or t.text('src/lib.rs').count('chat.pin') > 1)


WRONG = [
    ('ref+logs every time', {'src/db.rs': lambda s: s.replace('if chat.pinned != on {', 'if chat.pinned != on || on {')}, None),
    ('ref+name at the end', {'src/proto.rs': lambda s: s.replace('"chat.pin", "chat.rename"]', '"chat.rename", "chat.pin"]')}, None),
    ('ref+anything is off', {'src/proto.rs': lambda s: s.replace('_ => return Err("bad_fields"),\n            };', '_ => false,\n            };')}, None),
    ('ref+not sorted', {'src/db.rs': lambda s: s.replace('partition(|c| c.pinned)', 'partition(|_| true)')}, None),
    ('ref+no test', {'tests/asks.rs': lambda s: s[:s.index('\n#[test]\nfn a_pinned')]}, None),
]
