use super::kit::{BUDGET, model, outcome};
use crate::checker::CHECKER;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;
use twa_model::verdict::{Verdict, verdicts};

const FINISHES: &str = "StandardFinishes";
const POLL: &str = "do { yield Workflow::timer(5); } while (!yield Workflow::executeActivity('isPaid', [], null, 'bool'));";
const SECOND_POLL: &str = "do { yield Workflow::timer(5); } while (yield Workflow::executeActivity('isBusy', [], null, 'bool'));";

#[test]
fn a_loop_that_an_answer_leaves_holds() {
    let outcome = outcome("loops-poll", POLL, FINISHES);

    assert_eq!(outcome.verdict, Verdict::Holds);
    assert_eq!(outcome.reasons, ["Each loop of the workflow ends, because isPaid returns true at some time."]);
}

#[test]
fn two_loops_need_two_answers() {
    let outcome = outcome("loops-two", &format!("{POLL} {SECOND_POLL}"), FINISHES);

    assert_eq!(outcome.verdict, Verdict::Holds);
    assert_eq!(outcome.reasons, ["Each loop of the workflow ends, because isBusy returns false and isPaid returns true at some time."]);
}

#[test]
fn a_loop_that_no_answer_leaves_is_violated() {
    let outcome = outcome("loops-endless", "while (true) { yield Workflow::timer(5); yield Workflow::executeActivity('isPaid', [], null, 'bool'); }", FINISHES);

    assert_eq!(outcome.verdict, Verdict::Violated);
    assert!(outcome.reasons.is_empty(), "{outcome:?}");
}

#[test]
fn a_run_that_waits_for_ever_after_one_answer_is_violated() {
    let body = "if (!yield Workflow::executeActivity('isPaid', [], null, 'bool')) { yield Workflow::await(fn() => false); }";
    let outcome = outcome("loops-stuck", body, FINISHES);

    assert_eq!(outcome.verdict, Verdict::Violated);
}

#[test]
fn a_loop_that_ends_when_an_activity_succeeds_holds() {
    let body = "while (true) { try { yield Workflow::executeActivity('pay'); return 1; } catch (\\Throwable $error) { yield Workflow::timer(5); } }";
    let outcome = outcome("loops-retry", body, FINISHES);

    assert_eq!(outcome.verdict, Verdict::Holds);
    assert_eq!(outcome.reasons, ["Each loop of the workflow ends, because pay gives a result at some time."]);
}

#[test]
fn a_loop_on_unknown_data_needs_the_other_answer() {
    let outcome = outcome("loops-unknown", "while (file_exists('/lock')) { yield Workflow::timer(5); }", FINISHES);

    assert_eq!(outcome.verdict, Verdict::Holds);
    assert_eq!(outcome.reasons, ["Each loop of the workflow ends, because the unknown condition at src/Flow.php:41 in run is false at some time."]);
}

#[test]
fn a_loop_on_a_field_of_a_result_needs_the_other_answer() {
    let body = "do { yield Workflow::timer(5); $state = yield Workflow::executeActivity('state', [], null, 'array'); } while (!$state['done']);";
    let outcome = outcome("loops-field", body, FINISHES);

    assert_eq!(outcome.verdict, Verdict::Holds);
    assert_eq!(
        outcome.reasons,
        ["Each loop of the workflow ends, because state gives another result and the unknown condition at src/Flow.php:41 in run is true at some time."]
    );
}

#[test]
fn a_loop_without_an_answer_in_time_is_possible() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verdict-loop-time");
    fs::create_dir_all(&folder).unwrap();
    let checker = folder.join("checker.sh");
    fs::write(&checker, format!("#!/bin/sh\nif grep -q '<<Replies' Ways.tla 2>/dev/null; then exec sleep 60; fi\nexec {CHECKER} \"$@\"\n")).unwrap();
    fs::set_permissions(&checker, fs::Permissions::from_mode(0o755)).unwrap();
    let mut model = model("loop-time", POLL);
    model.checks.retain(|check| check.name == "StandardFinishes");
    let outcomes = verdicts(&checker, &folder, &model, BUDGET, Duration::from_secs(4)).unwrap();

    assert_eq!(outcomes[0].verdict, Verdict::Possible);
    assert_eq!(outcomes[0].reasons, ["The run stays in a loop. The loop can end when isPaid returns true.", "The class gets to its limit of time."]);
}
