use super::kit::{Case, case, small, started};
use crate::cancellation;
use crate::nexus::{self, UNKNOWN_FAILURE};
use std::path::PathBuf;
use twa_model::model::{Limits, Model};
use twa_model::workflow::Workflow;
use twa_php::index::Index;

const SECONDS: &str = "60";

fn holds(case: &Case) {
    case.write_pass();

    assert_eq!(case.square(), "");
}

#[test]
fn nexus_in_three_languages() {
    let files = nexus::model("square-nexus", &["EN", "FR", "DE"], &format!(", {UNKNOWN_FAILURE}"));

    holds(&started(files, "hello"));
}

#[test]
fn cancellation_scope() {
    holds(&started(cancellation::model("square-cancellation", 1), "CancellationScope.ComposeGreeting"));
}

#[test]
fn race_beside_an_open_await() {
    holds(&small("RacingBesideAwait", "square"));
}

#[test]
fn time_after_removed_operations() {
    holds(&small("Clocks", "square"));
}

#[test]
fn workflow_object_of_a_handler_that_did_not_start() {
    holds(&small("Tally", "square"));
}

#[test]
fn token_in_a_longer_text() {
    holds(&small("TokenLabel", "square"));
}

#[test]
fn object_of_a_side_effect() {
    holds(&small("BoxEffect", "square"));
}

#[test]
#[ignore = "for a change of a list or of the runtime: PROJECT=<folder of a PHP project>"]
fn workflows_of_a_project() {
    let index = Index::open(&PathBuf::from(std::env::var_os("PROJECT").unwrap()), vec![]).unwrap_or_else(|error| panic!("{error}"));
    let mut findings = vec![];
    for class in index.project_classes() {
        let Ok(Some(workflow)) = Workflow::of(&index, &class) else { continue };
        let limits = Limits { operations: 8, batch: 2, messages: (workflow.signals.len() + workflow.updates.len()).max(1) };
        let case = case(Model::of(&index, &workflow, limits), &format!("square-{}", class.replace('\\', ".")));
        case.write_pass();
        let Some(finding) = case.square_within(SECONDS) else {
            println!("{class} no difference in {SECONDS} seconds");
            continue;
        };
        println!("{class} complete {finding}");
        if !finding.is_empty() {
            findings.push((class, finding));
        }
    }

    assert_eq!(findings, vec![]);
}
