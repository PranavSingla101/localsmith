//! Reads the step a reply names on its last line, "Next: run the tests".

/// The model's "Next:" line: the last line of a reply, with or without Markdown bold. `None` if
/// it's missing, empty or says there is nothing.
pub fn next_line(reply: &str) -> Option<&str> {
    let text = next_text(reply.trim_end().lines().last()?)?;
    (!text.is_empty() && !nothing(text)).then_some(text)
}

/// What follows "Next:" on a line, or `None` if it isn't such a line. May be empty.
pub fn next_text(line: &str) -> Option<&str> {
    let line = line.trim();
    if !line.starts_with("Next") {
        return None;
    }
    line.split_once(':').map(|(_, text)| text.trim())
}

/// Whether some text says there is nothing.
pub fn nothing(text: &str) -> bool {
    text.to_lowercase().starts_with("no")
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
