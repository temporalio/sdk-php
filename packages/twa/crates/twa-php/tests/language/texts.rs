use std::fs;
use twa_php::language::{self, Mode, Operator, PLACES};

fn module(name: &str) -> String {
    fs::read_to_string(format!("{}/tla/{name}.tla", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn an_operator_has_a_text() {
    let text = language::text(&Operator::Add.row()).unwrap();

    assert_eq!(text.value, "KnownSum({0}, {1})");
    assert_eq!(text.error, Some("ArithmeticError({0}, {1}, \"+\")"));
    assert_eq!(language::text(&Mode::Value.row()).unwrap().value, "Initialized({0})");
    assert_eq!(PLACES.append, "WithLast({0}, {1})");
}

#[test]
fn an_operator_without_a_text_has_none() {
    assert_eq!(language::text(&Operator::ShiftLeft.row()), None);
    assert_eq!(language::text(&language::function("trim").unwrap().row()), None);
}

#[test]
fn the_model_never_stops_at_an_unknown_value() {
    assert_eq!(module("LanguageValues").matches("Assert(").count(), 0);
}
