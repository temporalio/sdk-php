use crate::content::{array_of, call, closure, list, object, text};
use twa_ir::effect::{Throws, Writes};
use twa_ir::value::Content;

#[test]
fn a_known_callback_raises_only_its_own_errors() {
    let effect = call("usort", &[array_of(text("a")), closure()]);

    assert!(effect.calls);
    assert_eq!(effect.throws, Throws::Nothing);
    assert_eq!(effect.writes, Writes::Nothing);
}

#[test]
fn an_unknown_callback_can_raise_anything() {
    let effect = call("usort", &[array_of(text("a")), Content::any()]);

    assert!(effect.calls);
    assert_eq!(effect.throws, Throws::Any);
}

#[test]
fn a_callback_gets_the_objects_of_the_array() {
    let effect = call("array_map", &[closure(), list([object("Order")])]);

    assert_eq!(effect.writes, Writes::Given);
    assert_eq!(effect.throws, Throws::Any);
}

#[test]
fn a_filter_without_a_callback_calls_nothing() {
    let effect = call("array_filter", &[list([object("Order")])]);

    assert!(!effect.calls);
    assert_eq!(effect.writes, Writes::Nothing);
    assert_eq!(effect.throws, Throws::Nothing);
}
