use crate::content::{any_text, array_of, bool, call, closure, int, list, object, result, text};
use twa_ir::effect::{Throws, Writes};
use twa_ir::value::Content;

#[test]
fn a_test_of_a_known_type_is_exact() {
    assert_eq!(result(&call("is_string", &[any_text()])), bool(true));
    assert_eq!(result(&call("is_string", &[list([])])), bool(false));
    assert_eq!(result(&call("is_string", &[Content::any()])), Content::bool());
}

#[test]
fn a_function_of_texts_raises_nothing_for_a_text() {
    let effect = call("strtolower", &[any_text()]);

    assert!(effect.is_pure());
    assert_eq!(effect.throws, Throws::Nothing);
}

#[test]
fn a_wrong_type_can_raise_a_type_error() {
    assert_eq!(call("strtolower", &[list([])]).throws, Throws::Classes(vec!["TypeError".into()]));
}

#[test]
fn a_missing_argument_raises() {
    assert_eq!(call("strtolower", &[]).throws, Throws::Classes(vec!["ArgumentCountError".into()]));
}

#[test]
fn an_object_as_a_text_runs_its_code() {
    let effect = call("strtolower", &[object("Order")]);

    assert_eq!(effect.throws, Throws::Any);
    assert_eq!(effect.writes, Writes::Given);
}

#[test]
fn a_function_without_a_row_gets_all_its_values() {
    let effect = call("iterator_apply", &[object("Order"), closure()]);

    assert_eq!(effect.writes, Writes::Given);
    assert_eq!(effect.throws, Throws::Any);
    assert!(effect.is_assumed);
}

#[test]
fn a_format_that_needs_more_values_can_raise() {
    assert_eq!(call("sprintf", &[text("%s"), int(1)]).throws, Throws::Nothing);
    assert_eq!(call("sprintf", &[text("%s %s"), int(1)]).throws, Throws::Classes(vec!["ArgumentCountError".into()]));
}

#[test]
fn an_encoding_of_objects_runs_their_code() {
    assert_eq!(call("json_encode", &[array_of(any_text())]).throws, Throws::Nothing);
    assert_eq!(call("json_encode", &[array_of(object("Order"))]).throws, Throws::Any);
}

#[test]
fn a_flag_makes_an_encoding_raise() {
    assert_eq!(call("json_encode", &[any_text(), int(4_194_304)]).throws, Throws::Classes(vec!["JsonException".into()]));
}
