use crate::content::{any_int, any_text, array_of, call, closure, either, int, list, null, object, result, text};
use twa_ir::effect::{Throws, Writes};
use twa_ir::value::{Content, Kinds};
use twa_php::language::{self, Operator};
use twa_php::versions::Versions;

fn raised(name: &str, operands: &[Content]) -> Throws {
    call(name, operands).throws
}

#[test]
fn a_search_can_find_nothing_in_a_full_array() {
    let found = result(&call("array_find", &[list([int(1)]), closure()]));

    assert_eq!(found, either([int(1), null()]));
}

#[test]
fn a_copy_is_a_new_object() {
    let copy = language::effect(&Operator::Clone.row(), &[object("DateTime")], Versions::ALL);

    assert_eq!(result(&copy), Content::instance("DateTime".into()));
}

#[test]
fn an_object_of_an_unknown_class_can_run_its_code() {
    assert_eq!(raised("strlen", &[Content::any_of(Kinds::OBJECT)]), Throws::Any);
}

#[test]
fn a_date_does_not_become_a_text() {
    assert_eq!(raised("strlen", &[object("DateTime")]), Throws::Classes(vec!["TypeError".into()]));
}

#[test]
fn an_object_in_an_open_result_is_not_known_after_the_call() {
    let writers = language::function("array_splice").unwrap().written();
    let left = language::effect(&writers[0].1, &[list([object("DateTime")]), any_int()], Versions::ALL);

    assert_eq!(left.writes, Writes::Given);
}

#[test]
fn a_replacement_table_does_not_go_with_a_third_argument() {
    assert_eq!(raised("strtr", &[any_text(), array_of(any_text())]), Throws::Nothing);
    assert_eq!(raised("strtr", &[any_text(), array_of(any_text()), any_text()]), Throws::Classes(vec!["TypeError".into()]));
}

#[test]
fn a_failed_match_keeps_the_old_value() {
    let writers = language::function("preg_match").unwrap().written();
    let old = language::effect(&writers[0].1, &[text("/a/"), any_text(), int(5)], Versions::ALL);

    assert!(result(&old).has(&twa_ir::graph::Constant::Int(5)));
}

#[test]
fn a_very_large_float_is_not_a_number_of_days() {
    let days = "Carbon\\CarbonInterval::days";

    assert_eq!(raised(days, &[Content::constant(twa_ir::graph::Constant::Float(twa_ir::graph::Float(1e20)))]), Throws::Classes(vec!["Exception".into()]));
    assert_eq!(raised(days, &[int(5)]), Throws::Nothing);
}

#[test]
fn a_wrong_argument_of_a_library_can_raise_anything() {
    assert_eq!(raised("Carbon\\CarbonImmutable::parse", &[list([])]), Throws::Any);
}

#[test]
fn a_date_with_a_missing_part_reads_the_clock() {
    let day = call("mktime", &[int(1), null(), int(1), int(1), int(1), int(2020)]);

    assert!(day.reads.contains(&twa_ir::effect::Read::Clock));
}
