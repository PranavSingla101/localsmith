//! Shows part of a file to a model.

/// The lines of `text` from number `from` on (the first is 1; 0 means 1 too), and a few words: "3 lines".
///
/// At most `lines` of them, and never more than 2,000. Lines stop before 30,000 letters are passed,
/// each counted with its line end. Every line shown ends with a line end. If anything is left out,
/// before or after, a last line says which are shown: "[lines 2-3 of 4; read others with from and lines]".
pub fn part(text: &str, from: usize, lines: Option<usize>) -> (String, String) {
    let all: Vec<&str> = text.lines().collect();
    let (start, mut shown, mut size) = (from.saturating_sub(1).min(all.len()), String::new(), 0);
    let mut end = start;
    for l in all.iter().skip(start).take(lines.unwrap_or(2000).min(2000)) {
        if size + l.len() > 30_000 {
            break;
        }
        (size, end) = (size + l.len() + 1, end + 1);
        shown.push_str(l);
        shown.push('\n');
    }
    if start > 0 || end < all.len() {
        shown += &format!("[lines {}-{end} of {}; read others with from and lines]", start + 1, all.len());
    }
    (shown, format!("{} lines", end - start))
}
