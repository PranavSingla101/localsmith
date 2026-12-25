//! Replaces a piece of a file's text, as an editing tool asks.

/// The file with `old` replaced by `new`. `old` must be found exactly once.
pub fn replace(text: &[u8], old: &str, new: &str) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(text).map_err(|_| "This file isn't UTF-8 text, so it can't be edited")?;
    if old.is_empty() {
        return Err("The text to replace is empty".into());
    }
    match text.matches(old).count() {
        0 => Err("The text to replace isn't in the file".into()),
        1 => Ok(text.replacen(old, new, 1).into_bytes()),
        n => Err(format!("The text to replace is found {n} times; it must be found once")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_found_once_is_replaced() {
        assert_eq!(replace(b"a\nb\n", "a\nb", "c").unwrap(), b"c\n");
        assert!(replace(b"a a", "a", "b").unwrap_err().contains("2 times"));
        assert!(replace(b"a", "x", "b").is_err() && replace(b"a", "", "b").is_err());
    }
}
