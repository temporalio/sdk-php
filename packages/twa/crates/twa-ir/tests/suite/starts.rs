use twa_ir::graph::Constant;
use twa_ir::value::{Content, Kinds};

fn text(text: &str) -> Content {
    Content::constant(Constant::text(text))
}

fn after(start: &str) -> Content {
    Content::text_after(&text(start))
}

fn both(first: &Content, second: &Content) -> Content {
    let mut both = first.clone();
    both.join(second, &mut vec![]);

    both
}

#[test]
fn a_text_after_a_constant_knows_its_start() {
    assert_eq!(after("@").open_start(), b"@");
    assert_eq!(Content::text_after(&after("@")), after("@"));
    assert_eq!(Content::text_after(&both(&text("ab"), &text("ac"))), after("a"));
}

#[test]
fn a_text_after_a_value_that_is_not_known_knows_no_start() {
    assert_eq!(Content::text_after(&Content::any_of(Kinds::TEXT)), Content::any_of(Kinds::TEXT));
    assert_eq!(Content::text_after(&both(&text("a"), &Content::constant(Constant::Int(1)))), Content::any_of(Kinds::TEXT));
    assert_eq!(Content::text_after(&both(&after("a"), &Content::any_of(Kinds::INT))), Content::any_of(Kinds::TEXT));
}

#[test]
fn two_texts_keep_the_start_that_both_have() {
    assert_eq!(both(&after("abc"), &after("abd")), after("ab"));
    assert_eq!(both(&after("abc"), &text("abd")), after("ab"));
    assert_eq!(both(&text("abd"), &after("abc")), after("ab"));
    assert_eq!(both(&after("a"), &after("b")), Content::any_of(Kinds::TEXT));
    assert_eq!(both(&after("a"), &Content::any_of(Kinds::TEXT)), Content::any_of(Kinds::TEXT));
}

#[test]
fn a_join_tells_that_the_start_is_shorter() {
    let mut own = after("abc");

    assert!(!own.join(&after("abcd"), &mut vec![]));
    assert!(own.join(&after("ab"), &mut vec![]));
    assert!(!own.join(&after("ab"), &mut vec![]));
}

#[test]
fn a_value_of_another_kind_does_not_change_the_start() {
    assert_eq!(both(&after("a"), &Content::any_of(Kinds::INT)).open_start(), b"a");
    assert_eq!(both(&after("a"), &Content::any_of(Kinds::INT)).keep(|part| !part.kinds().has(Kinds::TEXT)), Content::any_of(Kinds::INT));
}
