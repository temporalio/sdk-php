use std::path::Path;
use twa_lint::{Mark, lint_class};

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/php");

fn mark(class: &str) -> Mark {
    let report = lint_class(Path::new(PROJECT), class).unwrap_or_else(|error| panic!("{error}"));

    report.classes[0].mark()
}

#[test]
fn a_certain_finding_is_red() {
    assert_eq!(mark("App\\Lint\\DeepCallWorkflow"), Mark::Red);
}

#[test]
fn a_certain_and_a_possible_finding_are_red() {
    assert_eq!(mark("App\\Lint\\UnknownDate"), Mark::Red);
}

#[test]
fn only_possible_findings_are_yellow() {
    assert_eq!(mark("App\\Lint\\DynamicStatic"), Mark::Yellow);
}

#[test]
fn a_call_that_was_not_read_is_grey() {
    assert_eq!(mark("App\\Callables\\AbsentFunctionWorkflow"), Mark::Grey);
}

#[test]
fn a_class_with_no_finding_is_green() {
    assert_eq!(mark("App\\Lint\\CleanWorkflow"), Mark::Green);
}
