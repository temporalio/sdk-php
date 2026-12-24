use crate::rules::{outcomes, temporary, verdicts};
use crate::support::{options, project};
use serde_json::json;
use twa::{Cases, Error, Model, Project, Verdict};

fn standard(class: &str, settings: serde_json::Value) -> Vec<twa::Outcome> {
    let mut settings = settings;
    settings["standard"] = json!(true);

    outcomes(class, settings)
}

#[test]
fn transfer_passes_each_standard_check() {
    let outcomes = standard("App\\MoneyTransferWorkflow", json!({ "arguments": ["A", "B", "ref", 10], "failures": { "deposit": ["closed"] } }));

    assert_eq!(
        verdicts(&outcomes),
        [
            ("StandardCanFinish", Verdict::Holds, true, None),
            ("StandardFinishes", Verdict::Holds, true, None),
            ("StandardNoOpenOperationAtTheEnd", Verdict::Holds, true, None),
            ("StandardNoPhpError", Verdict::Holds, true, None),
            ("StandardHandlersFinishAtTheEnd", Verdict::Holds, true, None),
            ("StandardStarts_withdraw", Verdict::Holds, true, None),
            ("StandardStarts_deposit", Verdict::Holds, true, None),
        ]
    );
}

#[test]
fn the_failures_of_the_hint_start_the_compensations_of_the_trip() {
    let outcomes = standard("App\\TripBookingWorkflow", json!({ "arguments": ["Anna"] }));
    let message = outcomes.iter().find(|outcome| outcome.check == "StandardStarts_cancelCar").unwrap().message.clone().unwrap();
    let example = message.split_once("for example ").unwrap().1.split_once(", or run").unwrap().0;
    let mut hinted: serde_json::Value = serde_json::from_str(example).unwrap();
    hinted["arguments"] = json!(["Anna"]);

    let hinted_outcomes = standard("App\\TripBookingWorkflow", hinted);
    let starts: Vec<_> = verdicts(&hinted_outcomes).into_iter().filter(|(check, ..)| check.starts_with("StandardStarts_cancel")).collect();
    assert_eq!(
        starts,
        [
            ("StandardStarts_cancelCar", Verdict::Holds, true, None),
            ("StandardStarts_cancelHotel", Verdict::Holds, true, None),
            ("StandardStarts_cancelFlight", Verdict::Violated, false, Some("No run starts cancelFlight.")),
        ]
    );
}

#[test]
fn trip_without_a_failure_starts_no_compensation() {
    let outcomes = standard("App\\TripBookingWorkflow", json!({ "arguments": ["Anna"] }));

    let starts: Vec<_> = verdicts(&outcomes).into_iter().filter(|(check, ..)| check.starts_with("StandardStarts_")).collect();
    assert_eq!(
        starts,
        [
            ("StandardStarts_reserveCar", Verdict::Holds, true, None),
            (
                "StandardStarts_cancelCar",
                Verdict::Undetermined,
                false,
                Some(
                    "No run starts cancelCar in a world without failures. Give the option \"failures\", for example {\"failures\": {\"reserveCar\": [\"failed\"], \"bookHotel\": [\"failed\"], \"bookFlight\": [\"failed\"]}}, or run `twa audit`, which gives a failure to each operation."
                )
            ),
            ("StandardStarts_bookHotel", Verdict::Holds, true, None),
            (
                "StandardStarts_cancelHotel",
                Verdict::Undetermined,
                false,
                Some(
                    "No run starts cancelHotel in a world without failures. Give the option \"failures\", for example {\"failures\": {\"reserveCar\": [\"failed\"], \"bookHotel\": [\"failed\"], \"bookFlight\": [\"failed\"]}}, or run `twa audit`, which gives a failure to each operation."
                )
            ),
            ("StandardStarts_bookFlight", Verdict::Holds, true, None),
            (
                "StandardStarts_cancelFlight",
                Verdict::Undetermined,
                false,
                Some(
                    "No run starts cancelFlight in a world without failures. Give the option \"failures\", for example {\"failures\": {\"reserveCar\": [\"failed\"], \"bookHotel\": [\"failed\"], \"bookFlight\": [\"failed\"]}}, or run `twa audit`, which gives a failure to each operation."
                )
            ),
        ]
    );
}

#[test]
fn run_ends_with_an_open_activity() {
    let outcomes = standard("App\\Semantics\\OpenActivityWorkflow", json!({}));

    assert_eq!(verdicts(&outcomes)[2], ("StandardNoOpenOperationAtTheEnd", Verdict::Violated, false, Some("A run finishes with an open operation.")));
}

#[test]
fn forgotten_timer_is_a_finding_of_lint_and_not_an_open_operation() {
    let class = "App\\Lint\\ForgottenTimerWorkflow";
    let outcomes = standard(class, json!({}));
    let findings = twa::lint(&project(), class).unwrap();

    assert_eq!(verdicts(&outcomes)[2], ("StandardNoOpenOperationAtTheEnd", Verdict::Holds, true, None));
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].construct, "Workflow::timer()");
    assert_eq!(findings[0].reason, "dropped promise");
    assert_eq!(findings[0].line, 18);
}

#[test]
fn run_stops_with_a_php_error() {
    let outcomes = standard("App\\Semantics\\PhpErrorWorkflow", json!({}));

    assert_eq!(verdicts(&outcomes)[3], ("StandardNoPhpError", Verdict::Violated, false, Some("PHP raises an error in the workflow code.")));
}

#[test]
fn run_ends_while_a_signal_handler_runs() {
    let outcomes = standard("App\\Semantics\\RunningHandlerWorkflow", json!({ "signals": { "start": [[]] } }));

    assert_eq!(verdicts(&outcomes)[4], ("StandardHandlersFinishAtTheEnd", Verdict::Violated, false, Some("A run finishes while a handler is still running.")));
}

#[test]
fn run_that_waits_for_ever_does_not_finish() {
    let outcomes = standard("App\\Semantics\\RunningHandlerWorkflow", json!({}));

    assert_eq!(
        serde_json::to_value(&outcomes[1]).unwrap(),
        json!({
            "rule": "StandardFinishes",
            "check": "StandardFinishes",
            "passed": false,
            "verdict": "violated",
            "message": "A run of the workflow does not finish when each signal and update of the world arrives.",
            "trace": [{ "status": "running", "events": [{ "event": "start" }], "commands": [{ "command": "Ack" }] }],
            "loop": 0,
            "engine": "model"
        })
    );
}

#[test]
fn case_of_the_standard_checks_changes_the_verdict() {
    let world = json!({ "arguments": ["A", "B", "ref", 10], "failures": { "withdraw": ["no funds"], "deposit": ["closed"] } });
    let mut case = world.clone();
    case["standard"] = json!({ "given": { "results": { "withdraw": [] } } });

    let (world, case) = (standard("App\\MoneyTransferWorkflow", world), outcomes("App\\MoneyTransferWorkflow", case));

    assert_eq!(
        (verdicts(&world)[6], verdicts(&case)[6]),
        (("StandardStarts_deposit", Verdict::Holds, true, None), ("StandardStarts_deposit", Verdict::Violated, false, Some("No run starts deposit.")))
    );
}

#[test]
fn case_of_the_standard_checks_adds_a_failure() {
    let settings =
        json!({ "arguments": ["A", "B", "ref", 10], "failures": { "deposit": ["closed"] }, "standard": { "given": { "failures": { "deposit": ["busy"] } } } });

    let error = Cases::convert(&Project::open(&project()).unwrap(), "App\\MoneyTransferWorkflow", &options(settings)).err();

    assert_eq!(error, Some(Error::Project("The case of the standard checks adds the failure busy of deposit.".into())));
}

#[test]
fn rule_name_in_use_by_a_standard_check() {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "standard": true, "rules": { "StandardFinishes": { "eventually": "finished" } } });

    let error = Model::convert(&Project::open(&project()).unwrap(), "App\\MoneyTransferWorkflow", &options(settings)).err();

    assert_eq!(
        error,
        Some(Error::Project(
            "The rule name StandardFinishes is already in use, because the standard check StandardFinishes defines it. Give the rule another name.".into()
        ))
    );
}

#[test]
fn standard_finishes_when_each_message_arrives() {
    let outcomes = standard("App\\Semantics\\RunningHandlerWorkflow", json!({ "signals": { "start": [[]] } }));

    assert_eq!(verdicts(&outcomes)[1], ("StandardFinishes", Verdict::Holds, true, None));
}

#[test]
fn child_workflow_is_one_operation() {
    let outcomes = standard("App\\Semantics\\RepeatedChildWorkflow", json!({ "results": { "Child": ["ok"] }, "maxOperations": 1 }));

    assert_eq!(verdicts(&outcomes)[0], ("StandardCanFinish", Verdict::Holds, true, None));
}

#[test]
fn rule_name_in_use_by_a_standard_check_of_a_case() {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "standard": { "given": {} }, "rules": { "StandardFinishes": { "eventually": "finished" } } });

    let error = Cases::convert(&Project::open(&project()).unwrap(), "App\\MoneyTransferWorkflow", &options(settings)).err();

    assert_eq!(
        error,
        Some(Error::Project(
            "The rule name StandardFinishes is already in use, because the standard check StandardFinishes defines it. Give the rule another name.".into()
        ))
    );
}

const SIMILAR_NAMES: &str = r#"<?php

namespace Temporary;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SimilarNamesWorkflow
{
    #[WorkflowMethod('SimilarNames')]
    public function run()
    {
        yield Workflow::executeActivity('a.b', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        yield Workflow::executeActivity('a_b', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        return 1;
    }
}
"#;

#[test]
fn operations_with_similar_names_have_their_own_checks() {
    let outcomes = temporary(&[("SimilarNamesWorkflow", SIMILAR_NAMES)], "SimilarNamesWorkflow", json!({ "standard": true }));

    assert_eq!(
        verdicts(&outcomes),
        [
            ("StandardCanFinish", Verdict::Holds, true, None),
            ("StandardFinishes", Verdict::Holds, true, None),
            ("StandardNoOpenOperationAtTheEnd", Verdict::Holds, true, None),
            ("StandardNoPhpError", Verdict::Holds, true, None),
            ("StandardHandlersFinishAtTheEnd", Verdict::Holds, true, None),
            ("StandardStarts_a.b", Verdict::Holds, true, None),
            ("StandardStarts_a_b", Verdict::Holds, true, None),
        ]
    );
}

#[test]
fn run_that_gets_each_allowed_message_leaves_standard_finishes_undetermined() {
    let outcomes = standard("App\\SignalWorkflow", json!({ "signals": { "addName": [["Ann"]], "exit": [[]] }, "maxMessages": 2 }));

    assert_eq!(
        verdicts(&outcomes)[1],
        (
            "StandardFinishes",
            Verdict::Undetermined,
            false,
            Some(
                "A run is still open after the bound maxMessages = 2 stopped the messages. A larger maxMessages helps only when a fixed number of messages ends the run."
            )
        )
    );
}

#[test]
fn cancellation_does_not_have_to_arrive() {
    let outcomes = standard("App\\Semantics\\RunningHandlerWorkflow", json!({ "cancellable": true }));

    assert_eq!(
        verdicts(&outcomes)[1],
        ("StandardFinishes", Verdict::Violated, false, Some("A run of the workflow does not finish when each signal and update of the world arrives."))
    );
}

const LATE_ERROR: &str = r#"<?php

namespace Temporary;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateErrorWorkflow
{
    private bool $isPinged = false;

    #[WorkflowMethod('LateError')]
    public function run()
    {
        yield Workflow::await(fn() => $this->isPinged);
        yield Workflow::timer(1);
        throw new \ArithmeticError('late');
    }

    #[SignalMethod]
    public function ping(): void
    {
        $this->isPinged = true;
    }
}
"#;

#[test]
fn run_that_goes_on_after_the_message_bound_is_not_excused() {
    let outcomes = temporary(&[("LateErrorWorkflow", LATE_ERROR)], "LateErrorWorkflow", json!({ "signals": { "ping": [[]] }, "standard": true }));

    assert_eq!(
        verdicts(&outcomes)[1],
        ("StandardFinishes", Verdict::Violated, false, Some("A run of the workflow does not finish when each signal and update of the world arrives."))
    );
}
