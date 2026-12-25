use changed::named;

fn files(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("f{i}.rs")).collect()
}

#[test]
fn a_few_are_all_named() {
    assert_eq!(named(&files(2)), "f1.rs, f2.rs");
}

#[test]
fn the_model_is_told_how_many_more() {
    assert_eq!(named(&files(4)), "f1.rs, f2.rs, f3.rs, and 1 more");
}
