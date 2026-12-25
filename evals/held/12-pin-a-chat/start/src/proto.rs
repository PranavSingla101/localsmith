/// Every ask there is.
pub const NAMES: [&str; 3] = ["chat.delete", "chat.list", "chat.rename"];

#[derive(Debug, PartialEq)]
pub enum Ask {
    Delete { chat: u32 },
    List,
    Rename { chat: u32, title: String },
}

/// Reads one line. Fields are split by one space; a title is the rest of the line.
pub fn read(line: &str) -> Result<Ask, &'static str> {
    let (name, rest) = line.split_once(' ').unwrap_or((line, ""));
    if !NAMES.contains(&name) {
        return Err("no_such_ask");
    }
    let chat = |text: &str| text.parse::<u32>().map_err(|_| "bad_fields");
    match name {
        "chat.delete" => Ok(Ask::Delete { chat: chat(rest)? }),
        "chat.list" if line == name => Ok(Ask::List),
        "chat.rename" => {
            let (id, title) = rest.split_once(' ').ok_or("bad_fields")?;
            if title.trim().is_empty() {
                return Err("bad_fields");
            }
            Ok(Ask::Rename { chat: chat(id)?, title: title.trim().into() })
        }
        _ => Err("bad_fields"),
    }
}
