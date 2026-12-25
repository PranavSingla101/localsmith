//! Reads the step a reply names on its last line, "Next: run the tests".

/// The model's "Next:" line: the last line of a reply, with or without Markdown bold. `None` if
/// it's missing, empty or says there is nothing.
pub fn next_line(reply: &str) -> Option<&str> {
    let text = next_text(reply.trim_end().lines().last()?)?;
    (!text.is_empty() && !nothing(text)).then_some(text)
}

/// What may stand between "Next" and its colon: "Next steps:", "Next, in order:". Nothing else,
/// as "Next, run the tests: make test" or "Next sitting:" would give the wrong words.
const NEXT_HEADS: [&str; 7] = ["", "step", "steps", "up", "action", "actions", "in order"];

/// What follows "Next:" on a line, or `None` if it isn't such a line. May be empty.
pub fn next_text(line: &str) -> Option<&str> {
    let line = line.trim().trim_start_matches(|c| "*_#>-` ".contains(c));
    let word = line.get(..4).filter(|w| w.eq_ignore_ascii_case("next"))?;
    let (head, text) = line[word.len()..].split_once(':')?;
    let head = head.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    NEXT_HEADS.contains(&head.as_str()).then(|| text.trim_matches(|c| "*_ ".contains(c)))
}

/// Whether some text says there is nothing: "none — the rename is complete." What comes before
/// its first stop decides.
pub fn nothing(text: &str) -> bool {
    let text = text.trim_start_matches(|c| "(*_ ".contains(c));
    let first = text.split(" - ").next().unwrap_or("").split(|c| "—–.,;:(!)*_".contains(c)).next().unwrap_or("");
    let said = first.trim().to_lowercase();
    let words = ["none", "nothing", "n/a", "nothing left", "nothing else", "nothing to do", "none yet", "nothing yet"];
    words.contains(&said.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_line_names_the_next_step() {
        assert_eq!(next_line("Done.\nNext: run the tests"), Some("run the tests"));
        assert_eq!(next_line("Next: a\nDone."), None);
        assert_eq!(next_line("Next:"), None);
        assert_eq!(next_line(""), None);
    }
}
