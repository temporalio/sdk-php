use super::kit::{Case, small, started};
use crate::cancellation;
use crate::checker::Model;
use crate::nexus::{self, UNKNOWN_FAILURE};

fn same(full: &Case, reduced: &Case) {
    assert_eq!(reduced.verdicts(), full.verdicts());
    assert_eq!(reduced.outcomes(), full.outcomes());
}

fn nexus_in(languages: &[&str], errors: &str) {
    let model = |graph: &str| nexus::model(&format!("{graph}-{}-{}", languages.len(), errors.len()), languages, errors);

    same(&started(model("full"), "hello"), &started(model("reduced"), "hello").reduced());
}

fn cancellation_with(events: u32) {
    let model = |graph: &str| -> Model { cancellation::model(&format!("{graph}-cancellation-{events}"), events) };
    let operation = "CancellationScope.ComposeGreeting";

    same(&started(model("full"), operation), &started(model("reduced"), operation).reduced());
}

#[test]
fn nexus_in_two_languages() {
    nexus_in(&["EN", "FR"], "");
    nexus_in(&["EN", "FR"], &format!(", {UNKNOWN_FAILURE}"));
}

#[test]
fn nexus_in_three_languages() {
    nexus_in(&["EN", "FR", "DE"], "");
    nexus_in(&["EN", "FR", "DE"], &format!(", {UNKNOWN_FAILURE}"));
}

#[test]
#[ignore = "63,825 states"]
fn nexus_in_four_languages() {
    nexus_in(&["EN", "FR", "DE", "ES"], "");
    nexus_in(&["EN", "FR", "DE", "ES"], &format!(", {UNKNOWN_FAILURE}"));
}

#[test]
#[ignore = "1,458,657 states"]
fn nexus_in_five_languages() {
    nexus_in(&["EN", "FR", "DE", "ES", "TR"], "");
    nexus_in(&["EN", "FR", "DE", "ES", "TR"], &format!(", {UNKNOWN_FAILURE}"));
}

#[test]
fn cancellation_scope_with_one_event() {
    cancellation_with(1);
}

#[test]
#[ignore = "two minutes"]
fn cancellation_scope_with_two_events() {
    cancellation_with(2);
}

#[test]
fn activities_that_no_other_answer_ends() {
    same(&small("Parallel5", "full-verdicts"), &small("Parallel5", "reduced-verdicts").reduced());
}
