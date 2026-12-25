use crate::content::{any_int, any_text, array_of, call, either, int, list, null, object, result, text};
use twa_ir::effect::{Throws, Writes};
use twa_ir::value::Content;
use twa_php::language;
use twa_php::versions::Versions;

#[test]
fn a_slice_keeps_the_items() {
    let effect = call("array_slice", &[list([object("Order")]), int(1)]);

    assert_eq!(result(&effect), array_of(object("Order")));
    assert_eq!(effect.writes, Writes::Nothing);
    assert_eq!(effect.throws, Throws::Nothing);
}

#[test]
fn a_merge_joins_the_items() {
    let effect = call("array_merge", &[list([object("Order")]), list([text("a")])]);

    assert_eq!(result(&effect), array_of(either([object("Order"), text("a")])));
}

#[test]
fn a_shift_of_a_full_array_gives_an_item() {
    assert_eq!(result(&call("array_shift", &[list([object("Order")])])), object("Order"));
}

#[test]
fn a_shift_of_an_open_array_can_give_null() {
    assert_eq!(result(&call("array_shift", &[array_of(object("Order"))])), either([object("Order"), null()]));
}

#[test]
fn a_shift_writes_the_array() {
    let shift = language::function("array_shift").unwrap();
    let written = shift.written();
    let effect = language::effect(&written[0].1, &[list([object("Order")])], Versions::ALL);

    assert_eq!(written.len(), 1);
    assert_eq!(written[0].0, 0);
    assert_eq!(result(&effect), array_of(object("Order")));
    assert_eq!(effect.throws, Throws::Nothing);
}

#[test]
fn a_push_writes_the_new_value() {
    let push = language::function("array_push").unwrap();
    let effect = language::effect(&push.written()[0].1, &[list([text("a")]), object("Order")], Versions::ALL);

    assert_eq!(result(&effect), array_of(either([text("a"), object("Order")])));
}

#[test]
fn a_search_of_scalars_is_pure() {
    let effect = call("in_array", &[any_text(), array_of(any_text())]);

    assert!(effect.is_pure());
    assert_eq!(effect.throws, Throws::Nothing);
}

#[test]
fn a_largest_number_of_two_raises_nothing() {
    let effect = call("max", &[int(0), any_int()]);

    assert_eq!(effect.throws, Throws::Nothing);
    assert_eq!(result(&effect), either([int(0), any_int()]));
}

#[test]
fn a_largest_item_of_an_open_array_can_raise() {
    assert_eq!(call("max", &[array_of(any_int())]).throws, Throws::Classes(vec!["ValueError".into()]));
}

#[test]
fn an_unknown_array_keeps_the_objects_open() {
    assert_eq!(result(&call("array_values", &[array_of(Content::any())])), array_of(Content::any()));
}

#[test]
fn a_count_does_not_use_the_objects_of_an_array() {
    assert_eq!(call("count", &[list([object("Order")])]).writes, Writes::Nothing);
}
