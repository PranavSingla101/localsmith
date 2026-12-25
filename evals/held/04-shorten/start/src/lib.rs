//! Shortens a command's output for the model.

/// Most characters of output shown.
pub const SHOWN: usize = 6000;

/// The start and the end of a long output, with a note between.
pub fn shorten(text: &str) -> String {
    if text.len() <= SHOWN {
        return text.to_string();
    }
    let head = &text[..1000];
    let tail = &text[text.len() - 5000..];
    format!("{head}\n[… {} characters left out …]\n{tail}", text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_output_is_whole() {
        assert_eq!(shorten("ok\n"), "ok\n");
    }

    #[test]
    fn long_output_keeps_its_end() {
        assert!(shorten(&("x".repeat(9000) + "the end")).ends_with("the end"));
    }
}
