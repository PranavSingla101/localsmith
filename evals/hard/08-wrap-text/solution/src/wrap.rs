/// The lines of `text`, none with more than `width` letters. Its own line breaks and indents stay.
pub fn wrap(text: &str, width: usize) -> Result<Vec<String>, String> {
    if width == 0 {
        return Err("a line needs room for a letter".into());
    }
    let mut lines = vec![];
    for line in text.split('\n') {
        let words: Vec<&str> = line.split(' ').filter(|w| !w.is_empty()).collect();
        if words.is_empty() {
            lines.push(String::new());
            continue;
        }
        let indent = line.chars().take_while(|c| *c == ' ').count();
        let room = width.checked_sub(indent).filter(|r| *r > 0).ok_or("the indent leaves no room for a letter")?;
        let start = " ".repeat(indent);
        let (mut now, mut used) = (String::new(), 0);
        for word in words {
            let letters: Vec<char> = word.chars().collect();
            if used > 0 && used + 1 + letters.len() <= room {
                now.push(' ');
                now.push_str(word);
                used += 1 + letters.len();
                continue;
            }
            if used > 0 {
                lines.push(format!("{start}{now}"));
            }
            let mut pieces: Vec<String> = letters.chunks(room).map(|p| p.iter().collect()).collect();
            now = pieces.pop().unwrap_or_default();
            used = now.chars().count();
            lines.extend(pieces.iter().map(|p| format!("{start}{p}")));
        }
        lines.push(format!("{start}{now}"));
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_text() {
        assert_eq!(wrap("a cat", 10).unwrap(), ["a cat"]);
    }

    #[test]
    fn long_text() {
        assert_eq!(wrap("a  cat sat\n\n  on", 5).unwrap(), ["a cat", "sat", "", "  on"]);
        assert_eq!(wrap("a éééééé b", 4).unwrap(), ["a", "éééé", "éé b"]);
        assert!(wrap("a", 0).is_err());
    }
}
