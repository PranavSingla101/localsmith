use part::part;

#[test]
fn a_whole_file_has_no_note() {
    assert_eq!(part("a\nb\nc", 1, None), ("a\nb\nc\n".into(), "3 lines".into()));
    assert_eq!(part("a\nb\nc", 0, None).0, "a\nb\nc\n");
    assert_eq!(part("", 1, None), (String::new(), "0 lines".into()));
}

#[test]
fn a_part_says_which_lines() {
    let note = "[lines 2-3 of 4; read others with from and lines]";
    assert_eq!(part("a\nb\nc\nd\n", 2, Some(2)), (format!("b\nc\n{note}"), "2 lines".into()));
    assert!(part("a\nb\n", 2, None).0.ends_with("[lines 2-2 of 2; read others with from and lines]"));
    assert!(part("a\nb\n", 1, Some(1)).0.contains("lines 1-1 of 2"));
}

#[test]
fn from_past_the_end() {
    assert_eq!(part("a\nb", 9, None).1, "0 lines");
    assert!(part("a\nb", 9, None).0.starts_with("[lines 3-2 of 2"));
}

#[test]
fn at_most_2000_lines() {
    let text = "x\n".repeat(2500);
    assert_eq!(part(&text, 1, None).1, "2000 lines");
    assert_eq!(part(&text, 1, Some(2400)).1, "2000 lines");
}

#[test]
fn at_most_30000_letters() {
    // Each line counts with its line end.
    let text = format!("{}\n", "x".repeat(9_999)).repeat(4);
    assert_eq!(part(&text, 1, None).1, "3 lines");
    assert_eq!(part(&format!("{}\nab\n", "x".repeat(29_998)), 1, None).1, "1 lines");
    assert_eq!(part(&"x".repeat(30_001), 1, None).1, "0 lines");
}
