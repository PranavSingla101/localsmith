//! Shortens a command's output for the model.

/// Most characters of output shown.
pub const SHOWN: usize = 6000;

/// The first 1,000 and the last 5,000 characters, with a note of what's left out between.
pub fn shorten(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= SHOWN {
        return text.to_string();
    }
    let (head, tail) = (&chars[..1000], &chars[chars.len() - 5000..]);
    format!(
        "{}\n[… {} characters left out …]\n{}",
        String::from_iter(head),
        chars.len() - SHOWN,
        String::from_iter(tail)
    )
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
