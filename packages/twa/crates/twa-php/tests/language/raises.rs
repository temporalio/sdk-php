use crate::content::{any_int, any_text, array_of, bool, call, closure, int, list, object, text};
use twa_ir::effect::{Effect, Read, Throws, Writes};
use twa_ir::value::{Content, Kinds};
use twa_php::language::{self, Operator};
use twa_php::versions::Versions;

fn effect(operator: Operator, operands: &[Content]) -> Effect {
    language::effect(&operator.row(), operands, Versions::ALL)
}

fn raised(classes: &[&str]) -> Throws {
    Throws::Classes(classes.iter().map(|class| (*class).into()).collect())
}

fn any_array() -> Content {
    Content::any_of(Kinds::ARRAY)
}

#[test]
fn an_offset_of_a_wrong_kind_raises() {
    assert_eq!(effect(Operator::WithElement, &[list([]), list([]), int(1)]).throws, raised(&["TypeError"]));
    assert_eq!(effect(Operator::WithElement, &[list([]), object("Order"), int(1)]).throws, raised(&["TypeError"]));
    assert_eq!(effect(Operator::WithElement, &[list([]), any_text(), int(1)]).throws, Throws::Nothing);
}

#[test]
fn a_key_of_a_literal_of_a_wrong_kind_raises() {
    assert_eq!(effect(Operator::Map, &[any_array(), int(1)]).throws, raised(&["TypeError"]));
    assert_eq!(effect(Operator::Map, &[any_int(), int(1)]).throws, Throws::Nothing);
}

#[test]
fn an_array_that_can_be_full_raises() {
    assert_eq!(effect(Operator::WithLast, &[any_array(), int(1)]).throws, raised(&["Error"]));
    assert_eq!(effect(Operator::Spread, &[any_array(), list([int(1)])]).throws, raised(&["Error"]));
}

#[test]
fn an_array_with_a_free_key_is_not_full() {
    assert_eq!(effect(Operator::WithLast, &[list([int(1)]), int(1)]).throws, Throws::Nothing);
    assert_eq!(effect(Operator::WithLast, &[array_of(any_int()), int(1), bool(true)]).throws, Throws::Nothing);
    assert_eq!(effect(Operator::Spread, &[array_of(any_int()), list([int(1)]), bool(true)]).throws, Throws::Nothing);
}

#[test]
fn the_items_of_an_object_run_its_code() {
    let effect = effect(Operator::Items, &[object("Orders")]);

    assert!(effect.calls);
    assert_eq!(effect.throws, Throws::Any);
}

#[test]
fn the_items_of_an_array_run_no_code() {
    let effect = effect(Operator::Items, &[any_array()]);

    assert!(!effect.calls);
    assert_eq!(effect.throws, Throws::Nothing);
}

#[test]
fn the_error_level_is_a_state() {
    assert_eq!(effect(Operator::Silence, &[]).reads, vec![Read::Setting]);
    assert_eq!(effect(Operator::Restore, &[any_int()]).reads, vec![Read::Setting]);
}

#[test]
fn a_second_constructor_changes_the_object() {
    assert_eq!(call("Exception::__construct", &[object("Exception"), text("a")]).writes, Writes::First);
    assert_eq!(call("DateTime::__construct", &[object("DateTime"), text("2020-01-01")]).writes, Writes::First);
}

#[test]
fn a_method_that_gives_its_object_changes_it() {
    assert_eq!(call("DateTime::setTime", &[object("DateTime"), int(1), int(2)]).writes, Writes::First);
    assert_eq!(call("DateTimeImmutable::setTime", &[object("DateTimeImmutable"), int(1), int(2)]).writes, Writes::Nothing);
}

#[test]
fn the_text_of_an_exception_runs_code() {
    let effect = call("strtoupper", &[object("Exception")]);

    assert!(effect.calls);
    assert_eq!(effect.writes, Writes::Given);
}

#[test]
fn a_text_that_is_no_date_raises() {
    assert_eq!(call("intlcal_from_date_time", &[any_text()]).throws, raised(&["Exception"]));
    assert_eq!(call("intlcal_from_date_time", &[text("2020-01-01")]).throws, Throws::Nothing);
}

#[test]
fn a_function_without_an_encoding_reads_the_setting() {
    assert_eq!(call("mb_strlen", &[any_text()]).reads, vec![Read::Setting]);
    assert_eq!(call("mb_strlen", &[any_text(), text("UTF-8")]).reads, vec![]);
}

#[test]
fn an_array_before_the_callbacks_is_necessary() {
    assert_eq!(call("array_diff_ukey", &[list([]), any_text(), closure()]).throws, raised(&["TypeError"]));
}

#[test]
fn a_call_with_only_the_callbacks_raises() {
    assert_eq!(call("array_diff_uassoc", &[closure()]).throws, raised(&["ArgumentCountError"]));
}

#[test]
fn a_float_in_a_format_reads_the_locale() {
    assert_eq!(call("sprintf", &[text("%05.1f"), any_int()]).reads, vec![Read::Setting]);
    assert_eq!(call("sprintf", &[text("%'x5f"), any_int()]).reads, vec![Read::Setting]);
    assert_eq!(call("sprintf", &[text("%s of %d"), any_text(), any_int()]).reads, vec![]);
}
