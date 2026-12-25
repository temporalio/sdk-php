use std::path::Path;
use twa_model::model::{Limits, Model};
use twa_model::workflow::Workflow;
use twa_php::index::Index;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/php");

fn unknown(class: &str) -> Vec<(u32, String)> {
    let index = Index::open(Path::new(PROJECT), vec![]).unwrap_or_else(|error| panic!("{error}"));
    let workflow = Workflow::of(&index, class).unwrap_or_else(|missing| panic!("{missing}")).unwrap();
    let unknown = Model::of(&index, &workflow, Limits { operations: 8, batch: 2, messages: 1 }).unknown;

    unknown.into_iter().map(|own| (own.line, own.reason)).collect()
}

#[test]
fn a_registered_handler_with_a_calculated_name_is_unknown() {
    let reason = "a handler with a name or a function that the code calculates";

    assert_eq!(unknown("Example\\CalculatedName"), [(15, reason.to_string())]);
}

#[test]
fn a_warning_in_a_registered_closure_is_unknown_before_the_first_wait() {
    let reason = "a warning in this handler, because the SDK changes it into a BadMethodCallException";

    assert_eq!(unknown("Example\\RegisteredWarning"), [(17, reason.to_string())]);
}

#[test]
fn a_registered_closure_without_a_warning_is_known() {
    assert_eq!(unknown("Example\\RegisteredApproval"), []);
}
