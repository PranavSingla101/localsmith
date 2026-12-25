//! Hides the values of a `.env` file in a command's output.

/// The values in a `.env` file, 8 letters or longer, to hide from command output.
/// Shorter ones would hide ordinary words.
pub fn env_values(text: &str) -> Vec<String> {
    let mut found = vec![];
    for line in text.lines() {
        if let Some((_, value)) = line.split_once('=')
            && value.len() >= 8
        {
            found.push(value.to_string());
        }
    }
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
