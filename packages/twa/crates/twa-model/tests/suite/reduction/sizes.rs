use super::kit::{small, started};
use crate::nexus::{self, UNKNOWN_FAILURE};

fn closes(class: &str, states: u64) {
    assert_eq!(small(class, "full").files.verdict("BeforeTheBound"), "invariant");

    let reduced = small(class, "reduced").reduced().files;
    assert_eq!(reduced.verdict("BeforeTheBound"), "ok");
    assert_eq!(reduced.size().distinct, states);
}

#[test]
fn a_model_with_finished_records_gets_small() {
    let files = nexus::model("small-nexus", &["EN", "FR", "DE"], &format!(", {UNKNOWN_FAILURE}"));

    assert_eq!(started(files, "hello").reduced().files.size().distinct, 260);
}

#[test]
fn an_endless_loop_closes() {
    closes("Endless", 2);
}

#[test]
fn an_endless_loop_of_nexus_operations_closes() {
    closes("EndlessNexus", 4);
}

#[test]
fn a_loop_with_a_race_against_a_lasting_promise_closes() {
    closes("Racing", 5);
}

#[test]
fn a_loop_with_a_race_beside_an_open_await_closes() {
    closes("RacingBesideAwait", 5);
}
