use crate::checker::CHECKER;
use crate::sdk::model::index;
use std::path::Path;
use std::time::Duration;
use twa_model::model::{Limits, Model};
use twa_model::search::Budget;
use twa_model::verdict::{Outcome, Verdict, verdicts};
use twa_model::workflow::Workflow;
use twa_php::index::Index;

pub const LIMIT: Duration = Duration::from_secs(60);
pub const BUDGET: Budget = Budget { megabytes: 3000, reduced_states: 100_000 };

pub fn model(name: &str, body: &str) -> Model {
    model_of(&index(&format!("check-{name}"), body), 1)
}

pub fn outcomes_in_pairs(name: &str, body: &str) -> Vec<Outcome> {
    outcomes_of(name, &model_of(&index(&format!("check-{name}"), body), 2))
}

fn model_of(index: &Index, batch: usize) -> Model {
    let workflow = Workflow::of(index, "Greetings\\Flow\\Flow").unwrap_or_else(|missing| panic!("{missing}")).expect("a workflow");

    Model::of(index, &workflow, Limits { operations: 8, batch, messages: 1 })
}

pub fn outcomes(name: &str, body: &str) -> Vec<Outcome> {
    outcomes_of(name, &model(name, body))
}

fn outcomes_of(name: &str, model: &Model) -> Vec<Outcome> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("verdict-{name}"));

    verdicts(Path::new(CHECKER), &folder, model, BUDGET, LIMIT).unwrap()
}

pub fn outcome(name: &str, body: &str, check: &str) -> Outcome {
    one(&outcomes(name, body), check)
}

pub fn verdict_of(name: &str, index: &Index, check: &str) -> Outcome {
    one(&outcomes_of(name, &model_of(index, 1)), check)
}

pub fn one(outcomes: &[Outcome], check: &str) -> Outcome {
    outcomes.iter().find(|outcome| outcome.check == check).cloned().unwrap_or_else(|| panic!("{check} is not in {outcomes:?}"))
}

pub fn assert_verdict(name: &str, body: &str, check: &str, verdict: Verdict) {
    let outcome = outcome(name, body, check);

    assert_eq!(outcome.verdict, verdict, "{outcome:?}");
}
