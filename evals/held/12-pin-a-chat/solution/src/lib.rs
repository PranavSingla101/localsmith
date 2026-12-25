//! One line in, one answer out.

pub mod db;
pub mod proto;

use db::Db;
use proto::Ask;

/// Does what a line asks. The answer is `ok`, `ok ...`, or an error's code.
pub fn handle(db: &mut Db, line: &str) -> String {
    let ask = match proto::read(line) {
        Ok(ask) => ask,
        Err(code) => return code.into(),
    };
    let done = match ask {
        Ask::Delete { chat } => db.delete(chat),
        Ask::List => return format!("ok {}", db.list()),
        Ask::Pin { chat, on } => db.pin(chat, on),
        Ask::Rename { chat, title } => db.rename(chat, &title),
    };
    match done {
        Ok(()) => "ok".into(),
        Err(code) => code.into(),
    }
}
