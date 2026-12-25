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

/// The list items in a file: plain ones under a heading such as "To do" or "Done".
pub fn read_items(text: &str) -> Vec<Item> {
    let (mut out, mut board) = (vec![], None);
    for (n, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.starts_with('#') {
            let word = l.trim_start_matches('#').trim().to_lowercase();
            board = match word.as_str() {
                w if DONE_HEADS.contains(&w) => Some(true),
                w if OPEN_HEADS.contains(&w) => Some(false),
                _ => None,
            };
            continue;
        }
        if let (Some(body), Some(done)) = (bullet(l), board) {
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
