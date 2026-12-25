//! Reads the open and finished items out of a project's notes.

/// Headings a plain list item is done, or open, under. Lower case.
const DONE_HEADS: [&str; 3] = ["done", "finished", "completed"];
const OPEN_HEADS: [&str; 11] = [
    "to do", "todo", "next", "next up", "next step", "next steps", "doing", "in progress", "waiting", "blocked",
    "backlog",
];

/// One list item.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub text: String,
    /// Its line in the file; the first is 1.
    pub line: u32,
    pub done: bool,
}

/// The list items in a file: `- [ ]` and `- [x]` anywhere, and plain ones under a heading such as
/// "To do" or "Done", or under a smaller heading inside it.
pub fn read_items(text: &str) -> Vec<Item> {
    let (mut out, mut board) = (vec![], None::<(bool, usize)>);
    for (n, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.starts_with('#') {
            let level = l.len() - l.trim_start_matches('#').len();
            let h = l.trim_start_matches('#').trim().to_lowercase();
            let word = h.trim_end_matches(':').trim_end();
            board = match (DONE_HEADS.contains(&word), OPEN_HEADS.contains(&word)) {
                (false, false) => board.filter(|b| b.1 > 1 && level > b.1), // the file's title covers nothing
                (done, _) => Some((done, level)),
            };
            continue;
        }
        let Some(rest) = bullet(l) else { continue };
        let (done, body) = match rest.get(..4).map(str::to_lowercase).as_deref() {
            Some("[ ] ") => (false, &rest[4..]),
            Some("[x] ") => (true, &rest[4..]),
            _ => match board {
                Some((d, _)) => (d, rest),
                None => continue,
            },
        };
        if !body.trim().is_empty() {
            out.push(Item { text: body.trim().into(), line: n as u32 + 1, done });
        }
    }
    out
}

/// A list line's text: `- `, `* `, `+ `, `1. ` or `1) `.
fn bullet(l: &str) -> Option<&str> {
    let number = l.trim_start_matches(|c: char| c.is_ascii_digit());
    let numbered = || [". ", ") "].iter().find_map(|b| number.strip_prefix(b)).filter(|_| number.len() < l.len());
    ["- ", "* ", "+ "].iter().find_map(|b| l.strip_prefix(b)).or_else(numbered)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(String, u32, bool)> {
        read_items(text).into_iter().map(|i| (i.text, i.line, i.done)).collect()
    }

    #[test]
    fn plain_items_go_by_their_heading() {
        let text = "# Notes\n- not one\n## To do\n- a\n1. b\n## Done\n* c\n## Ideas\n- d\n";
        assert_eq!(found(text), [("a".into(), 4, false), ("b".into(), 5, false), ("c".into(), 7, true)]);
    }
}
