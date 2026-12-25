use crate::content::{any_text, bool, closure, either, int, list, object, result, text};
use twa_ir::effect::{Effect, Throws};
use twa_ir::graph::Constant;
use twa_ir::value::Content;
use twa_php::language;
use twa_php::versions::Versions;

fn call(name: &str, operands: &[Content], versions: Versions) -> Effect {
    let (class, method) = name.split_once("::").unwrap_or(("", name));
    let function = if class.is_empty() { language::function(method) } else { language::method(class, method) };

    language::effect(&function.unwrap().row(), operands, versions)
}

fn raised(classes: &[&str]) -> Throws {
    Throws::Classes(classes.iter().map(|class| (*class).into()).collect())
}

#[test]
fn a_function_is_absent_before_its_version() {
    let effect = call("array_find", &[list([text("a")]), closure()], Versions::before(4));

    assert_eq!(effect.throws, raised(&["Error"]));
    assert!(!effect.returns);
}

#[test]
fn a_function_is_there_from_its_version() {
    let effect = call("array_find", &[list([text("a")]), closure()], Versions::since(4));

    assert_eq!(effect.throws, Throws::Nothing);
    assert!(effect.returns);
}

#[test]
fn a_range_has_the_answers_of_all_its_versions() {
    let effect = call("array_find", &[list([text("a")]), closure()], Versions::ALL);

    assert_eq!(effect.throws, raised(&["Error"]));
    assert!(effect.returns);
}

#[test]
fn a_text_that_is_no_interval_gives_false_before_its_exception() {
    let has_false = |versions| result(&call("DateInterval::createFromDateString", &[any_text()], versions)).has(&Constant::Bool(false));
    let throws = |versions| call("DateInterval::createFromDateString", &[any_text()], versions).throws;

    assert!(has_false(Versions::only(2)));
    assert!(!has_false(Versions::since(3)));
    assert!(has_false(Versions::ALL));
    assert_eq!(throws(Versions::only(2)), Throws::Nothing);
    assert_eq!(throws(Versions::since(3)), raised(&["Exception"]));
    assert_eq!(throws(Versions::ALL), raised(&["Exception"]));
}

#[test]
fn an_argument_is_too_much_before_its_version() {
    let throws = |versions| call("strrchr", &[any_text(), text("a"), bool(true)], versions).throws;

    assert_eq!(throws(Versions::only(2)), raised(&["ArgumentCountError"]));
    assert_eq!(throws(Versions::since(3)), Throws::Nothing);
    assert_eq!(throws(Versions::ALL), raised(&["ArgumentCountError"]));
}

#[test]
fn a_flag_without_a_meaning_raises_in_the_later_versions() {
    let throws = |flag, versions| call("pathinfo", &[any_text(), int(flag)], versions).throws;

    assert_eq!(throws(3, Versions::before(5)), Throws::Nothing);
    assert_eq!(throws(3, Versions::since(5)), raised(&["ValueError"]));
    assert_eq!(throws(1, Versions::since(5)), Throws::Nothing);
}

#[test]
fn an_object_that_becomes_a_text_keeps_the_answers_of_the_version() {
    let effect = call("dateinterval::createfromdatestring", &[object("Exception")], Versions::before(3));

    assert_eq!(result(&effect), either([Content::instance("DateInterval".into()), bool(false)]));
}
