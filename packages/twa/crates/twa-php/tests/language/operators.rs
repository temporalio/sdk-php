use crate::content::{any_int, any_text, array_of, bool, closure, either, int, list, null, object, result, text};
use twa_ir::effect::{Throws, Writes};
use twa_ir::graph::{Constant, Meaning, Row};
use twa_ir::value::{Content, Kinds};
use twa_php::language::{self, Mode, Operator};
use twa_php::versions::Versions;

#[test]
fn numbers_of_operators_and_modes_are_fixed() {
    assert_eq!(Operator::Add.row().number, 0);
    assert_eq!(Operator::Restore.row().number, 41);
    assert_eq!(Mode::Value.row().number, 100);
    assert_eq!(Mode::Property.row().number, 109);
}

#[test]
fn a_sum_of_numbers_raises_nothing() {
    let effect = language::effect(&Operator::Add.row(), &[any_int(), int(1)], Versions::ALL);

    assert_eq!(effect.throws, Throws::Nothing);
    assert_eq!(result(&effect), Content::any_of(Kinds::INT | Kinds::FLOAT));
}

#[test]
fn a_sum_with_a_text_can_raise_a_type_error() {
    let effect = language::effect(&Operator::Add.row(), &[any_text(), int(1)], Versions::ALL);

    assert_eq!(effect.throws, Throws::Classes(vec!["TypeError".into()]));
}

#[test]
fn a_division_by_a_known_number_raises_nothing() {
    let effect = language::effect(&Operator::Divide.row(), &[any_int(), int(2)], Versions::ALL);

    assert_eq!(effect.throws, Throws::Nothing);
}

#[test]
fn a_division_by_an_open_number_can_raise() {
    let effect = language::effect(&Operator::Modulo.row(), &[any_int(), any_int()], Versions::ALL);

    assert_eq!(effect.throws, Throws::Classes(vec!["DivisionByZeroError".into()]));
}

#[test]
fn a_union_of_arrays_holds_the_items_of_both() {
    let effect = language::effect(&Operator::Add.row(), &[list([object("Order")]), list([text("a")])], Versions::ALL);

    assert_eq!(result(&effect), crate::content::array_of(crate::content::either([object("Order"), text("a")])));
}

#[test]
fn a_text_of_an_object_runs_its_code() {
    let effect = language::effect(&Operator::ToText.row(), &[object("Order")], Versions::ALL);

    assert_eq!(effect.writes, Writes::Given);
    assert_eq!(effect.throws, Throws::Any);
}

#[test]
fn a_comparison_of_scalars_runs_no_code() {
    let effect = language::effect(&Operator::Less.row(), &[any_text(), any_int()], Versions::ALL);

    assert!(effect.is_pure());
    assert_eq!(effect.throws, Throws::Nothing);
}

#[test]
fn folds_give_the_result_of_the_language() {
    let folded = |operator: Operator, constants: &[Constant]| operator.row().fold.unwrap()(constants);

    assert_eq!(folded(Operator::Add, &[Constant::Int(2), Constant::text("3")]), Some(Constant::Int(5)));
    assert_eq!(folded(Operator::Divide, &[Constant::Int(6), Constant::Int(3)]), Some(Constant::Int(2)));
    assert_eq!(folded(Operator::Divide, &[Constant::Int(6), Constant::Int(0)]), None);
    assert_eq!(folded(Operator::Concat, &[Constant::Int(6), Constant::Null]), Some(Constant::text("6")));
    assert_eq!(folded(Operator::Equal, &[Constant::Int(0), Constant::text("a")]), Some(Constant::Bool(false)));
    assert_eq!(folded(Operator::Equal, &[Constant::text("10"), Constant::text(" 10")]), Some(Constant::Bool(true)));
    assert_eq!(folded(Operator::Less, &[Constant::Null, Constant::Int(-5)]), Some(Constant::Bool(true)));
}

#[test]
fn a_read_of_an_absent_value_gives_null() {
    assert_eq!(Mode::Value.row().fold.unwrap()(&[Constant::Absent]), Some(Constant::Null));
    assert_eq!(Mode::IsSet.row().fold.unwrap()(&[Constant::Absent]), Some(Constant::Bool(false)));
}

fn answer(row: &Row, operand: Content) -> Content {
    result(&language::effect(row, &[operand], Versions::ALL))
}

#[test]
fn a_null_test_of_a_value_that_cannot_be_null_is_false() {
    assert_eq!(answer(&Operator::IsNull.row(), any_int()), bool(false));
    assert_eq!(answer(&Operator::IsNull.row(), object("Order")), bool(false));
}

#[test]
fn a_null_test_of_a_value_that_can_be_null_is_open() {
    assert_eq!(answer(&Operator::IsNull.row(), either([any_int(), null()])), Content::bool());
    assert_eq!(answer(&Operator::IsNull.row(), Content::any_or_absent()), Content::bool());
}

#[test]
fn a_null_test_of_nothing_is_true() {
    assert_eq!(Operator::IsNull.row().fold.unwrap()(&[Constant::Null]), Some(Constant::Bool(true)));
    assert_eq!(Operator::IsNull.row().fold.unwrap()(&[Constant::Absent]), Some(Constant::Bool(true)));
}

#[test]
fn a_closure_and_an_array_with_an_item_are_true() {
    for value in [closure(), list([any_int()])] {
        assert_eq!(answer(&Operator::ToBool.row(), value.clone()), bool(true));
        assert_eq!(answer(&Mode::IsEmpty.row(), value), bool(false));
    }
}

#[test]
fn an_array_without_items_is_false() {
    assert_eq!(answer(&Operator::ToBool.row(), list([])), bool(false));
    assert_eq!(answer(&Mode::IsEmpty.row(), list([])), bool(true));
}

#[test]
fn a_value_that_can_be_true_and_false_has_no_answer() {
    for value in [any_int(), any_text(), array_of(any_int()), object("SimpleXMLElement"), either([closure(), null()])] {
        assert_eq!(answer(&Operator::ToBool.row(), value.clone()), Content::bool());
        assert_eq!(answer(&Mode::IsEmpty.row(), value), Content::bool());
    }
}

#[test]
fn a_count_of_an_exact_array_is_exact() {
    let effect = crate::content::call("count", &[list([int(1), text("a")])]);

    assert_eq!(result(&effect), int(2));
    assert_eq!(effect.throws, Throws::Nothing);
}

#[test]
fn a_comparison_has_the_meaning_of_the_engine() {
    assert_eq!(Operator::Identical.row().meaning, Meaning::Same);
    assert_eq!(Operator::ToBool.row().meaning, Meaning::Truth);
    assert_eq!(result(&language::effect(&Operator::Identical.row(), &[int(1), bool(true)], Versions::ALL)), Content::bool());
}

#[test]
fn two_dates_compare_without_an_error() {
    assert_eq!(language::effect(&Operator::Less.row(), &[object("DateTimeImmutable"), object("DateTime")], Versions::ALL).throws, Throws::Nothing);
    assert_eq!(language::effect(&Operator::Less.row(), &[object("DateTimeImmutable"), any_text()], Versions::ALL).throws, Throws::Any);
}
