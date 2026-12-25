use crate::checker::{Model, number};
use crate::reduction::kit::small;
use twa_model::checks::{Facts, standard};
use twa_model::model::SPECIFICATION;

const RUNTIME: &str = include_str!("../worlds/RepeatedAnswer.tla");
const WORLD: &str = "---- MODULE Model ----
EXTENDS Values

VARIABLES state, batch

CONSTANT Uninitialized

OwnState == <<>>

Watched == <<>>

Cut(s) == FALSE

Signals == {}

Updates == {}

MaxMessages == 0

";

#[test]
fn an_answer_that_changes_no_number_is_a_step_of_an_endless_run() {
    let check = standard(&Facts::default()).into_iter().find(|check| check.name == "StandardFinishes").unwrap();
    let world = format!("{WORLD}{SPECIFICATION}\n{} == {}\n\n====\n", check.name, check.formula);
    let model = Model::with_files("repeated-answer", world, "WorkflowRuntime.tla", RUNTIME);

    assert_eq!(model.verdict("StandardFinishes"), "liveness");
}

#[test]
fn the_search_for_an_endless_run_does_not_divide_a_state_by_its_deliveries() {
    let files = small("Parallel5", "fairness").files;

    assert_eq!(number(&files.report("StandardFinishes"), "distinct"), files.size().distinct);
}
