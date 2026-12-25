//! Clean names for model files.

/// A clean name and a build from a file's name or an Ollama tag.
pub fn shown(raw: &str) -> (String, String) {
    let (mut words, mut build) = (vec![], vec![]);
    for t in raw.split(['-', ':']) {
        if t.starts_with('Q') {
            build.push(t.to_string());
        } else {
            words.push(word(t));
        }
    }
    (words.join(" "), build.join("-"))
}

/// The first letter as a capital.
fn word(t: &str) -> String {
    t[..1].to_ascii_uppercase() + &t[1..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_gets_a_capital() {
        assert_eq!(shown("mistral").0, "Mistral");
    }
}
