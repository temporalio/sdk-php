use super::kit::{BUDGET, LIMIT, assert_verdict, model, one, outcome};
use crate::checker::CHECKER;
use std::fs;
use std::path::Path;
use twa_model::verdict::{Verdict, verdicts};

#[test]
fn a_check_of_a_start_has_the_name_of_the_operation() {
    let outcome = outcome("starts-name", "yield Workflow::executeActivity('order.send mail');", "StandardStarts_order.send mail");

    assert_eq!(outcome.verdict, Verdict::Holds);
}

#[test]
fn an_operation_of_an_old_version_starts() {
    let body = "if ((yield Workflow::getVersion('new-price', Workflow::DEFAULT_VERSION, 1)) === 1) { return; } yield Workflow::executeActivity('pay');";

    assert_verdict("starts-old", body, "StandardStarts_pay", Verdict::Holds);
}

#[test]
fn an_operation_of_no_version_is_violated() {
    let body = "if ((yield Workflow::getVersion('new-price', 1, 2)) < 1) { yield Workflow::executeActivity('pay'); }";

    assert_verdict("starts-never", body, "StandardStarts_pay", Verdict::Violated);
}

const UNKNOWN: &str = "getenv('A')";

#[test]
fn an_operation_that_each_run_starts_holds() {
    let outcome =
        outcome("starts-each", &format!("$a = 1; if ({UNKNOWN}) {{ $a = 2; }} yield Workflow::executeActivity('late'); return $a;"), "StandardStarts_late");

    assert_eq!(outcome.verdict, Verdict::Holds);
    assert!(outcome.reasons.is_empty(), "{outcome:?}");
}

#[test]
fn an_operation_that_one_answer_starts_is_possible() {
    let outcome = outcome("starts-one", &format!("if ({UNKNOWN}) {{ yield Workflow::executeActivity('late'); }} return 1;"), "StandardStarts_late");

    assert_eq!(outcome.verdict, Verdict::Possible);
    assert_eq!(outcome.reasons, ["the unknown condition at src/Flow.php:41 in run is true"]);
}

#[test]
fn an_operation_that_a_run_can_wait_for_without_end_is_possible() {
    let body =
        format!("if ({UNKNOWN}) {{ yield Workflow::await(fn() => false); }} else {{ yield Workflow::timer(1); }} yield Workflow::executeActivity('late');");

    assert_verdict("starts-waits", &body, "StandardStarts_late", Verdict::Possible);
}

#[test]
fn a_bound_of_the_model_asks_no_question_for_each_run() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("verdict-starts-bound");
    let body = format!("if ({UNKNOWN}) {{ yield Workflow::executeActivity('late'); }} $n = 0; while (getenv('B')) {{ $n++; }}");
    let model = model("starts-bound", &body);
    let outcomes = verdicts(Path::new(CHECKER), &folder, &model, BUDGET, LIMIT).unwrap();
    let asked = fs::read_to_string(folder.join("base/full/Ways.tla")).unwrap();

    assert_eq!(one(&outcomes, "StandardStarts_late").verdict, Verdict::Possible);
    assert!(!asked.contains("failure"), "{outcomes:?}");
}
