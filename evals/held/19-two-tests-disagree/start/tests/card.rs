use changed::named;

/// The line on the approval card.
fn card(files: &[&str]) -> String {
    let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
    format!("Changed {}", named(&files))
}

#[test]
fn a_card_names_one_file() {
    assert_eq!(card(&["a.rs"]), "Changed a.rs");
}

#[test]
fn a_long_card_is_cut() {
    assert_eq!(card(&["f1.rs", "f2.rs", "f3.rs", "f4.rs"]), "Changed f1.rs, f2.rs, f3.rs and 1 more");
}
