use gate::{Answer, Class, class_of, decide, is_protected, log};

#[test]
fn git_is_protected() {
    assert_eq!(class_of("a/.git/config"), Class::Protected);
    assert!(is_protected(".git") && !is_protected("src/protected.rs"));
    assert_eq!(decide(Class::Protected, false), Answer::Refuse);
}

#[test]
fn the_log_reads_back() {
    for class in [Class::Normal, Class::Control, Class::Secret, Class::Protected] {
        assert_eq!(log::from_word(log::word(class)), Some(class));
    }
}
