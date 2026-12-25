//! Hides the values of a `.env` file in a command's output.

/// The values in a `.env` file, 8 letters or longer, to hide from command output.
/// Shorter ones would hide ordinary words.
pub fn env_values(text: &str) -> Vec<String> {
    let mut found: Vec<String> = text
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let line = line.strip_prefix("export ").unwrap_or(line);
            let (_, value) = line.split_once('=').filter(|_| !line.starts_with('#'))?;
            let value = value.trim();
            let inside = |q: char| value.strip_prefix(q).and_then(|v| v.strip_suffix(q));
            let value = inside('"').or_else(|| inside('\'')).unwrap_or(value);
            (value.chars().count() >= 8).then(|| value.to_string())
        })
        .collect();
    // Longest first, so a value inside another is not hidden half way.
    found.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    found.dedup();
    found
}

/// Text with each value replaced.
pub fn hide_values(text: &str, values: &[String]) -> String {
    values.iter().fold(text.to_string(), |t, v| t.replace(v.as_str(), "[secret hidden]"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_hidden() {
        let values = env_values("KEY=abcdefgh\nPORT=8080\n");
        assert_eq!(hide_values("key is abcdefgh on 8080", &values), "key is [secret hidden] on 8080");
    }
}
