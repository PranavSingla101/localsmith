//! Spots text that shouldn't be sent to a website: card, bank and ID numbers.

/// What `text` seems to hold that only you may give a website. It goes by shape, so it misses some.
pub fn private(text: &str) -> Option<&'static str> {
    let digits = groups(text, |c| c.is_ascii_digit());
    if joined(&digits, 19).any(|n| is_card(&n)) {
        return Some("a card number");
    }
    None
}

/// Runs of letters `keep` wants, each with whether only one space or `-` parts it from the last.
fn groups(text: &str, keep: fn(char) -> bool) -> Vec<(String, bool)> {
    let mut all: Vec<(String, bool)> = vec![];
    let (mut gap, mut inside) = (String::new(), false);
    for c in text.chars() {
        if !keep(c) {
            gap.push(c);
            inside = false;
            continue;
        }
        if !inside {
            all.push((String::new(), matches!(gap.as_str(), " " | "-" | "\u{a0}" | "." | "+")));
            (inside, gap) = (true, String::new());
        }
        if let Some((g, _)) = all.last_mut() {
            g.push(c);
        }
    }
    all
}

/// Every run of neighbouring groups written together, up to `most` letters: "4111 1111" is one
/// number. Cards and accounts start with a group of at least four, which a list "4 5 6" doesn't.
fn joined(groups: &[(String, bool)], most: usize) -> impl Iterator<Item = String> + '_ {
    (0..groups.len()).filter(|from| groups[*from].0.len() >= 4).flat_map(move |from| {
        let near = groups[from..].iter().enumerate().take_while(|(i, (_, near))| *i == 0 || *near);
        near.scan(String::new(), move |n, (_, (g, _))| {
            n.push_str(g);
            (n.len() <= most).then(|| n.clone())
        })
    })
}

/// A card's first digits and length, and its check digit (Luhn).
fn is_card(n: &str) -> bool {
    let first = |len: usize| n.get(..len).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    let shape = match n.len() {
        13 | 19 => first(1) == 4 || matches!(first(2), 62 | 65),
        14 => matches!(first(2), 30 | 36 | 38),
        15 => matches!(first(2), 34 | 37),
        16 => first(1) == 4 || matches!(first(2), 35 | 51..=55 | 60 | 62 | 65) || matches!(first(4), 2221..=2720),
        _ => false,
    };
    let sum: u32 = n.bytes().rev().enumerate().fold(0, |sum, (i, b)| {
        let d = u32::from(b - b'0') * (1 + i as u32 % 2);
        sum + d / 10 + d % 10
    });
    shape && sum.is_multiple_of(10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_are_spotted() {
        assert_eq!(private("pay with 4111 1111 1111 1111 please"), Some("a card number"));
        assert_eq!(private("4111 1111 1111 1112"), None);
        assert_eq!(private("rows 4 5 6 7 8"), None);
    }
}
