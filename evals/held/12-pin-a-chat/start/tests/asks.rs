use asks::{db::Db, handle};

#[test]
fn chats_are_listed_renamed_and_deleted() {
    let mut db = Db::default();
    db.add("Hello");
    db.add("Fix cart");
    assert_eq!(handle(&mut db, "chat.list"), "ok 2:Fix cart, 1:Hello");
    assert_eq!(handle(&mut db, "chat.rename 2 Fix the cart"), "ok");
    assert_eq!(handle(&mut db, "chat.delete 1"), "ok");
    assert_eq!(handle(&mut db, "chat.list"), "ok 2:Fix the cart");
    assert_eq!(handle(&mut db, "chat.delete 1"), "no_chat");
    assert_eq!(handle(&mut db, "chat.delete x"), "bad_fields");
    assert_eq!(handle(&mut db, "chat.paint 1"), "no_such_ask");
    assert_eq!(db.log, ["chat.rename 2", "chat.delete 1"]);
}
