//! Clean names for model files.

/// A clean name and a build from a file's name or an Ollama tag: "Qwen4-35B-A3B-UD-Q2_K_XL"
/// is "Qwen 4 35B" and "UD-Q2_K_XL"; "gemma4:12b" is "Gemma 4 12B". Shrinking words go to the
/// build; active-size words ("A3B"), "It" and "Instruct" are left out.
pub fn shown(raw: &str) -> (String, String) {
    let (mut words, mut build) = (vec![], vec![]);
    let parts = raw.split(['-', ':', ' ']).filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case("latest"));
    for (i, t) in parts.enumerate() {
        let lower = t.to_ascii_lowercase();
        if is_size(t) {
            words.push(t.to_ascii_uppercase());
        } else if (t.len() > 2 && lower.starts_with('a') && is_size(&lower[1..]))
            || ["it", "instruct", "gguf"].contains(&&*lower)
        {
            continue;
        } else if i > 0 && is_shrink(t) {
            build.push(t.to_ascii_uppercase());
        } else {
            words.push(word(t));
        }
    }
    (words.join(" "), build.join("-"))
}

/// "35B", "1.5b".
fn is_size(t: &str) -> bool {
    let n = t.trim_end_matches(['b', 'B']);
    n.len() + 1 == t.len() && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// A shrinking word: "Q4_K_M", "iq2_xxs", "UD", or any word in capitals that isn't a number
/// ("GSQ", "RCO").
fn is_shrink(t: &str) -> bool {
    let l = t.to_ascii_lowercase();
    let q = l
        .strip_prefix('i')
        .unwrap_or(&l)
        .strip_prefix('q')
        .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
    let capitals = t.chars().any(|c| c.is_ascii_uppercase()) && !t.chars().any(|c| c.is_ascii_lowercase());
    q || ["ud", "f16", "bf16", "fp16"].contains(&&*l) || capitals
}

/// "qwen3.6" is "Qwen 3.6"; "Mini" stays.
fn word(t: &str) -> String {
    let letters = t.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(t.len());
    let first = t.chars().next().map_or(0, char::len_utf8);
    let mut w = t[..first].to_uppercase() + &t[first..];
    if letters >= 3 && t[letters..].starts_with(|c: char| c.is_ascii_digit()) {
        w.insert(letters, ' ');
    }
    w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_gets_a_capital() {
        assert_eq!(shown("mistral").0, "Mistral");
    }
}
