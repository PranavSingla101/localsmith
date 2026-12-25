//! Replaces a piece of a file's text, as an editing tool asks.

/// The file with `old` replaced by `new`. `old` must be found exactly once. The model writes
/// plain line breaks: they match Windows ones too, and `new` gets the endings of the lines it replaces.
pub fn replace(text: &[u8], old: &str, new: &str) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(text).map_err(|_| "This file isn't UTF-8 text, so it can't be edited")?;
    if old.is_empty() {
        return Err("The text to replace is empty".into());
    }
    let plain = old.replace("\r\n", "\n");
    let mut tries = vec![old.to_string()];
    for other in [plain.replace('\n', "\r\n"), plain.clone()] {
        if !tries.contains(&other) {
            tries.push(other);
        }
    }
    let found: Vec<(usize, &String)> = tries.iter().flat_map(|t| text.match_indices(t.as_str()).map(move |(i, _)| (i, t))).collect();
    match found[..] {
        [] => Err("The text to replace isn't in the file".into()),
        [(at, t)] => {
            let end = at + t.len();
            let new = new.replace("\r\n", "\n");
            let new = if windows(text, at) { new.replace('\n', "\r\n") } else { new };
            Ok([&text[..at], &new, &text[end..]].concat().into_bytes())
        }
        _ => Err(format!("The text to replace is found {} times; it must be found once", found.len())),
    }
}

/// Whether the lines from `at` on use Windows endings: by their own, else the one that ends
/// the line, else the one before it.
fn windows(text: &str, at: usize) -> bool {
    let first = text[at..].find('\n').map(|i| at + i);
    let near = first.or_else(|| text[..at].rfind('\n'));
    near.is_some_and(|i| i > 0 && text.as_bytes()[i - 1] == b'\r')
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
