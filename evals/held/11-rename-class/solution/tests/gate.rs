use gate::{Answer, Class, class_of, decide, is_untouchable, log};

#[test]
fn git_is_untouchable() {
    assert_eq!(class_of("a/.git/config"), Class::Untouchable);
    assert!(is_untouchable(".git") && !is_untouchable("src/protected.rs"));
    assert_eq!(decide(Class::Untouchable, false), Answer::Refuse);
}

#[test]
fn the_log_reads_back() {
    for class in [Class::Normal, Class::Control, Class::Secret, Class::Untouchable] {
        assert_eq!(log::from_word(log::word(class)), Some(class));
    }
}
