use crate::support::{OUT_OF_MEMORY, options, project, specification};
use serde_json::{Value, json};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};
use twa::{Cases, Error, Model, Outcome, Project, Verdict};

fn convert(rule: Value) -> Option<Error> {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "rules": rule });

    Model::convert(&Project::open(&project()).unwrap(), "App\\MoneyTransferWorkflow", &options(settings)).err()
}

pub fn outcomes(class: &str, settings: Value) -> Vec<Outcome> {
    let cases = Cases::convert(&Project::open(&project()).unwrap(), class, &options(settings)).unwrap();

    checked(|directory| cases.check(directory))
}

pub fn temporary(files: &[(&str, &str)], class: &str, settings: Value) -> Vec<Outcome> {
    let directory = twa::temp_directory("project").unwrap();
    std::fs::create_dir_all(directory.join("src")).unwrap();
    std::fs::write(directory.join("composer.json"), r#"{"autoload": {"psr-4": {"Temporary\\": "src"}}}"#).unwrap();
    for (name, source) in files {
        std::fs::write(directory.join(format!("src/{name}.php")), source).unwrap();
    }
    std::os::unix::fs::symlink(project().join("vendor"), directory.join("vendor")).unwrap();
    let outcomes = Cases::convert(&Project::open(&directory).unwrap(), &format!("Temporary\\{class}"), &options(settings))
        .and_then(|cases| cases.check(&directory.join("model")));
    std::fs::remove_dir_all(&directory).unwrap();

    outcomes.unwrap()
}

fn check_model(model: &Model) -> Vec<Outcome> {
    checked(|directory| model.check(directory))
}

fn checked(check: impl FnOnce(&Path) -> Result<Vec<Outcome>, Error>) -> Vec<Outcome> {
    attempted(check).unwrap()
}

fn attempted(check: impl FnOnce(&Path) -> Result<Vec<Outcome>, Error>) -> Result<Vec<Outcome>, Error> {
    let directory = twa::temp_directory("rules").unwrap();
    let outcomes = check(&directory);
    std::fs::remove_dir_all(&directory).unwrap();

    outcomes
}

fn check_tuples(rules: Value) -> Vec<Outcome> {
    outcomes("App\\ContinueAsNewWorkflow", json!({ "arguments": { "last": [2, 2], "more": [1, 2] }, "rules": rules }))
}

fn transfer_completes(settings: Value) -> Vec<Outcome> {
    let mut settings = settings;
    settings["arguments"] = json!(["A", "B", "ref", 10]);
    settings["rules"] = json!({ "Completes": { "eventually": { "status": "completed" } } });

    outcomes("App\\MoneyTransferWorkflow", settings)
}

#[test]
fn goal_after_the_bound_is_not_reached() {
    let outcomes = transfer_completes(json!({ "maxOperations": 1 }));

    assert_eq!(
        (outcomes[0].verdict, outcomes[1].check.as_str(), outcomes[1].passed, outcomes[1].message.as_deref()),
        (
            Verdict::Undetermined,
            "CompletesReaches",
            false,
            Some("The rule Completes does not get to its goal before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.")
        )
    );
}

#[test]
fn goal_inside_the_bound_is_reached() {
    let outcomes = transfer_completes(json!({ "maxOperations": 2 }));

    assert_eq!((outcomes[0].passed, outcomes[1].check.as_str(), outcomes[1].passed), (true, "CompletesReaches", true));
}

#[test]
fn side_effect_is_not_an_operation() {
    let settings = json!({ "arguments": ["B", 0], "maxOperations": 1, "rules": { "Completes": { "eventually": { "status": "completed" } } } });

    let outcomes = outcomes("App\\MoneyBatchWorkflow", settings);

    assert_eq!((outcomes[0].passed, outcomes[1].check.as_str(), outcomes[1].passed), (true, "CompletesReaches", true));
}

#[test]
fn transfer_with_one_operation_does_not_reach_the_goal() {
    let outcomes = transfer_completes(json!({ "maxOperations": 1 }));

    assert_eq!((outcomes[1].check.as_str(), outcomes[1].passed), ("CompletesReaches", false));
}

#[test]
fn run_that_ends_without_the_goal_violates_a_bounded_rule() {
    let outcomes = transfer_completes(json!({ "maxOperations": 3, "failures": { "deposit": ["closed"] } }));

    assert_eq!(
        (outcomes[0].passed, outcomes[0].message.as_deref(), outcomes[1].check.as_str(), outcomes[1].passed),
        (false, Some("The rule Completes is violated."), "CompletesReaches", true)
    );
}

#[test]
fn endless_workflow_gets_to_its_goal_before_the_bound() {
    let settings =
        json!({ "arguments": ["user"], "maxOperations": 9, "rules": { "Charges": { "eventually": { "completed": "Subscription.chargeMonthlyFee" } } } });

    let outcomes = outcomes("App\\SubscriptionWorkflow", settings);

    assert_eq!((outcomes[0].verdict, outcomes[1].check.as_str(), outcomes[1].passed), (Verdict::Undetermined, "ChargesReaches", true));
}

#[test]
fn outcome_of_each_tuple_is_reachable() {
    let outcomes = check_tuples(json!({ "Completes": { "reachable": { "status": "completed" } }, "Continues": { "reachable": { "status": "continued" } } }));

    assert_eq!((outcomes[0].passed, outcomes[1].passed), (true, true));
}

#[test]
fn violation_of_one_tuple_shows_the_tuple() {
    let outcomes = check_tuples(json!({ "NeverContinues": { "never": { "status": "continued" } } }));

    assert_eq!((outcomes[0].passed, &outcomes[0].trace[0].events), (false, &json!([{ "event": "start", "arguments": "more" }])));
}

#[test]
fn closed_run_after_the_bound_violates_a_bounded_rule() {
    let settings =
        json!({ "arguments": { "good": [false], "bad": [true] }, "maxOperations": 1, "rules": { "Completes": { "eventually": { "status": "completed" } } } });

    let outcomes = outcomes("App\\Semantics\\LeaveEarlyWorkflow", settings);

    assert_eq!(
        (outcomes[0].passed, outcomes[0].message.as_deref(), &outcomes[0].trace[0].events, &outcomes[0].trace.last().unwrap().status),
        (false, Some("The rule Completes is violated."), &json!([{ "event": "start", "arguments": "bad" }]), &json!("continued"))
    );
}

#[test]
fn condition_after_the_bound_does_not_apply() {
    let rule = json!({ "leadsTo": { "from": { "started": "deposit" }, "to": { "completed": "deposit" } } });

    let outcomes = outcomes("App\\MoneyTransferWorkflow", json!({ "arguments": ["A", "B", "ref", 10], "maxOperations": 1, "rules": { "Deposits": rule } }));

    assert_eq!(
        (outcomes[1].check.as_str(), outcomes[1].passed, outcomes[1].message.as_deref()),
        (
            "DepositsApplies",
            false,
            Some("The condition of the rule Deposits never holds before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.")
        )
    );
}

#[test]
fn rule_name_in_use_by_the_model() {
    let error = convert(json!({ "BatchSize": { "eventually": "finished" } }));

    assert_eq!(error, Some(Error::Project("The rule name BatchSize is already in use, because the model defines it. Give the rule another name.".into())));
}

#[test]
fn rule_name_in_use_by_the_values_module() {
    let error = convert(json!({ "Max": { "eventually": "finished" } }));

    assert_eq!(
        error,
        Some(Error::Project("The rule name Max is already in use, because the module PhpValues of the model defines it. Give the rule another name.".into()))
    );
}

#[test]
fn rule_name_in_use_by_the_module_of_the_shared_values() {
    let error = convert(json!({ "Same": { "eventually": "finished" } }));

    assert_eq!(
        error,
        Some(Error::Project("The rule name Same is already in use, because the module Values of the model defines it. Give the rule another name.".into()))
    );
}

#[test]
fn rule_name_in_use_by_a_derived_check() {
    let error = convert(json!({ "Done": { "when": { "condition": "finished", "then": "finished" } }, "DoneApplies": { "eventually": "finished" } }));

    assert_eq!(
        error,
        Some(Error::Project("The rule name DoneApplies is already in use, because the rule Done defines it. Give the rule another name.".into()))
    );
}

#[test]
fn check_with_a_relative_output_directory() {
    let directory = twa::temp_directory("relative").unwrap();
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("options.json"), r#"{"arguments": ["A", "B", "ref", 10], "rules": {"Ends": {"eventually": "finished"}}}"#).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .arg("check")
        .arg(project())
        .args(["App\\MoneyTransferWorkflow", "output", "options.json"])
        .current_dir(&directory)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&directory).unwrap();

    let expected =
        json!([{ "class": "App\\MoneyTransferWorkflow", "rule": "Ends", "check": "Ends", "passed": true, "verdict": "holds", "message": null, "trace": [] }]);
    assert_eq!(serde_json::from_slice::<Value>(&output.stdout).ok(), Some(expected), "{}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn trace_keys_do_not_depend_on_the_module_text() {
    let settings =
        json!({ "arguments": ["A", "B", "ref", 10], "failures": { "deposit": ["closed"] }, "rules": { "NeverFails": { "never": { "status": "failed" } } } });
    let mut model = Model::convert(&Project::open(&project()).unwrap(), "App\\MoneyTransferWorkflow", &options(settings)).unwrap();
    model.module = model.module.replacen("VARIABLES state, batch", "VARIABLES state, batch\n\nOrder == [value |-> 0, ok |-> 0, id |-> 0, event |-> 0]", 1);

    let outcomes = check_model(&model);

    assert_eq!(serde_json::to_string(&outcomes[0].trace[1].events).unwrap(), r#"[{"event":"reply","id":1,"ok":true,"value":null}]"#);
}

#[test]
fn rule_name_must_be_an_identifier() {
    let error = convert(json!({ "2nd rule": { "eventually": "finished" } }));

    assert_eq!(error, Some(Error::Project("The rule name 2nd rule is not an identifier.".into())));
}

#[test]
fn rule_with_an_unknown_status() {
    let error = convert(json!({ "Done": { "eventually": { "status": "done" } } }));

    assert_eq!(error, Some(Error::Project("The status done does not exist.".into())));
}

#[test]
fn rule_with_an_unknown_property() {
    let error = convert(json!({ "Balance": { "always": { "equals": [{ "property": ["balance"] }, { "value": 0 }] } } }));

    assert_eq!(error, Some(Error::Project("The workflow has no property balance in the rule Balance. Change or remove balance.".into())));
}

pub fn verdicts(outcomes: &[Outcome]) -> Vec<(&str, Verdict, bool, Option<&str>)> {
    outcomes.iter().map(|outcome| (outcome.check.as_str(), outcome.verdict, outcome.passed, outcome.message.as_deref())).collect()
}

fn transfer(settings: Value, rules: Value) -> Vec<Outcome> {
    let mut settings = settings;
    settings["arguments"] = json!(["A", "B", "ref", 10]);
    settings["rules"] = rules;

    outcomes("App\\MoneyTransferWorkflow", settings)
}

#[test]
fn rule_that_holds_has_the_verdict_holds() {
    let outcomes = transfer(json!({}), json!({ "Ends": { "eventually": "finished" } }));

    assert_eq!(verdicts(&outcomes), [("Ends", Verdict::Holds, true, None)]);
}

#[test]
fn broken_rule_has_the_verdict_violated() {
    let outcomes = transfer(json!({ "failures": { "deposit": ["closed"] } }), json!({ "NeverFails": { "never": { "status": "failed" } } }));

    assert_eq!(verdicts(&outcomes), [("NeverFails", Verdict::Violated, false, Some("The rule NeverFails is violated."))]);
}

#[test]
fn condition_that_never_holds_is_vacuous() {
    let rule = json!({ "when": { "condition": { "failed": "deposit" }, "then": { "status": "failed" } } });

    let outcomes = transfer(json!({}), json!({ "FailedDeposit": rule }));

    assert_eq!(
        verdicts(&outcomes),
        [
            ("FailedDeposit", Verdict::Holds, true, None),
            (
                "FailedDepositApplies",
                Verdict::Vacuous,
                false,
                Some(
                    "The condition of the rule FailedDeposit never holds: {\"failed\":\"deposit\"}. Give the options that make it hold: \"signals\", \"failures\", \"results\" or \"cancellable\" for more events, or a larger \"maxOperations\"."
                )
            )
        ]
    );
}

#[test]
fn goal_after_the_bound_is_undetermined() {
    let outcomes = transfer(json!({ "maxOperations": 1 }), json!({ "Completes": { "eventually": { "status": "completed" } } }));

    assert_eq!(
        verdicts(&outcomes),
        [
            (
                "Completes",
                Verdict::Undetermined,
                false,
                Some("The check Completes found no violation before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.")
            ),
            (
                "CompletesReaches",
                Verdict::Undetermined,
                false,
                Some("The rule Completes does not get to its goal before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.")
            )
        ]
    );
}

#[test]
fn bounded_condition_after_the_bound_is_undetermined() {
    let rule = json!({ "leadsTo": { "from": { "started": "deposit" }, "to": { "completed": "deposit" } } });

    let outcomes = transfer(json!({ "maxOperations": 1 }), json!({ "Deposits": rule }));

    assert_eq!(
        verdicts(&outcomes)[1],
        (
            "DepositsApplies",
            Verdict::Undetermined,
            false,
            Some("The condition of the rule Deposits never holds before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.")
        )
    );
}

#[test]
fn bounded_condition_that_never_holds_is_vacuous() {
    let rule = json!({ "leadsTo": { "from": { "failed": "deposit" }, "to": { "status": "failed" } } });

    let outcomes = transfer(json!({ "maxOperations": 3 }), json!({ "FailedDeposit": rule }));

    assert_eq!(
        verdicts(&outcomes)[1],
        (
            "FailedDepositApplies",
            Verdict::Vacuous,
            false,
            Some(
                "The condition of the rule FailedDeposit never holds: {\"failed\":\"deposit\"}. Give the options that make it hold: \"signals\", \"failures\", \"results\" or \"cancellable\" for more events, or a larger \"maxOperations\"."
            )
        )
    );
}

#[test]
fn violated_temporal_rule_gives_the_start_of_its_loop() {
    let outcomes = transfer(json!({ "failures": { "deposit": ["closed"] } }), json!({ "Completes": { "eventually": { "status": "completed" } } }));

    assert_eq!((outcomes[0].trace.len(), outcomes[0].r#loop), (3, Some(2)));
}

#[test]
fn status_never_goes_from_failed_to_completed() {
    let rule = json!({ "step": { "from": { "status": "failed" }, "to": { "not": { "status": "completed" } } } });

    let outcomes = transfer(json!({ "failures": { "deposit": ["closed"] } }), json!({ "FailedStays": rule }));

    assert_eq!(verdicts(&outcomes), [("FailedStays", Verdict::Holds, true, None), ("FailedStaysApplies", Verdict::Holds, true, None)]);
}

#[test]
fn step_that_breaks_the_rule_ends_the_trace() {
    let rule = json!({ "step": { "from": { "status": "running" }, "to": { "not": { "status": "failed" } } } });

    let outcomes = transfer(json!({ "failures": { "deposit": ["closed"] } }), json!({ "RunningDoesNotFail": rule }));

    let last = outcomes[0].trace.last().unwrap();
    assert_eq!(
        (outcomes[0].verdict, outcomes[0].trace.len(), &last.status, &last.events),
        (
            Verdict::Violated,
            3,
            &json!("failed"),
            &json!([{ "event": "reply", "id": 2, "ok": false, "error": { "class": "ActivityFailure", "message": "", "previous": { "class": "ApplicationFailure", "message": "closed", "previous": null } } }])
        )
    );
}

#[test]
fn step_from_a_state_that_never_holds_is_vacuous() {
    let rule = json!({ "step": { "from": { "status": "failed" }, "to": { "status": "failed" } } });

    let outcomes = transfer(json!({}), json!({ "FailedStays": rule }));

    assert_eq!(
        verdicts(&outcomes),
        [
            ("FailedStays", Verdict::Holds, true, None),
            (
                "FailedStaysApplies",
                Verdict::Vacuous,
                false,
                Some(
                    "The condition of the rule FailedStays never holds: {\"status\":\"failed\"}. Give the options that make it hold: \"signals\", \"failures\", \"results\" or \"cancellable\" for more events, or a larger \"maxOperations\"."
                )
            )
        ]
    );
}

#[test]
fn step_from_the_initial_state_applies() {
    let rule = json!({ "step": { "from": { "status": "new" }, "to": { "status": "running" } } });

    let outcomes = transfer(json!({}), json!({ "Starts": rule }));

    assert_eq!(verdicts(&outcomes), [("Starts", Verdict::Holds, true, None), ("StartsApplies", Verdict::Holds, true, None)]);
}

#[test]
fn model_error_names_the_rule() {
    let settings = json!({ "rules": { "Ends": { "eventually": "finished" } } });
    let cases = Cases::convert(&Project::open(&project()).unwrap(), "App\\Semantics\\EqualExceptionsWorkflow", &options(settings)).unwrap();

    let outcomes = attempted(|directory| cases.check(directory)).unwrap();

    assert_eq!(
        verdicts(&outcomes),
        [("Ends", Verdict::Error, false, Some("The check Ends of the rule Ends stops with an error: The model does not tell two equal exceptions apart."))]
    );
}

#[test]
fn completed_deposit_follows_one_withdrawal() {
    let rule = json!({ "when": { "condition": { "completed": "deposit" }, "then": { "equals": [{ "calls": "withdraw" }, { "value": 1 }] } } });

    let outcomes = transfer(json!({}), json!({ "OneWithdrawal": rule }));

    assert_eq!(verdicts(&outcomes), [("OneWithdrawal", Verdict::Holds, true, None), ("OneWithdrawalApplies", Verdict::Holds, true, None)]);
}

#[test]
fn deposit_is_called_with_the_sum() {
    let rule = json!({ "when": { "condition": { "started": "deposit" }, "then": { "calledWith": { "name": "deposit", "arguments": ["B", "ref", 10] } } } });

    let outcomes = transfer(json!({}), json!({ "DepositsTheSum": rule }));

    assert_eq!(verdicts(&outcomes), [("DepositsTheSum", Verdict::Holds, true, None), ("DepositsTheSumApplies", Verdict::Holds, true, None)]);
}

#[test]
fn open_deposit_follows_a_completed_withdrawal() {
    let rule = json!({ "when": { "condition": { "open": "deposit" }, "then": { "completed": "withdraw" } } });

    let outcomes = transfer(json!({}), json!({ "DepositAfterWithdrawal": rule }));

    assert_eq!(verdicts(&outcomes), [("DepositAfterWithdrawal", Verdict::Holds, true, None), ("DepositAfterWithdrawalApplies", Verdict::Holds, true, None)]);
}

#[test]
fn received_messages_are_counted_by_name() {
    let test = json!({ "and": [{ "status": "completed" }, { "equals": [{ "received": "addName" }, { "value": 2 }] }, { "equals": [{ "received": "exit" }, { "value": 1 }] }] });
    let settings = json!({ "signals": { "addName": [["Ann"]], "exit": [[]] }, "maxMessages": 3, "rules": { "TwoNames": { "reachable": test } } });

    let outcomes = outcomes("App\\SignalWorkflow", settings);

    assert_eq!(verdicts(&outcomes), [("TwoNames", Verdict::Holds, true, None)]);
}

#[test]
fn ghost_state_adds_no_distinct_state_to_the_signal_fixture() {
    let distinct = |rules: Value| {
        let settings = json!({ "signals": { "addName": [["Ann"], ["Bob"]], "exit": [[]] }, "maxMessages": 3, "batchSize": 2, "rules": rules });
        specification("App\\SignalWorkflow", &options(settings)).check()["distinct"].clone()
    };

    let without = distinct(json!({ "Ends": { "eventually": "finished" } }));
    let with = distinct(json!({ "Exits": { "reachable": { "equals": [{ "received": "exit" }, { "value": 1 }] } } }));

    assert_eq!((without, with), (json!(65), json!(65)));
}

#[test]
fn message_that_the_workflow_does_not_receive() {
    let error = convert(json!({ "Stops": { "reachable": { "equals": [{ "received": "stop" }, { "value": 1 }] } } }));

    assert_eq!(error, Some(Error::Project("The workflow has no signal or update stop in the rule Stops. Change or remove stop.".into())));
}

#[test]
fn operation_that_never_succeeds_fails_the_run() {
    let rules = json!({ "Fails": { "eventually": { "status": "failed" } }, "Completes": { "reachable": { "status": "completed" } } });

    let outcomes = transfer(json!({ "results": { "deposit": [] }, "failures": { "deposit": ["closed"] } }), rules);

    assert_eq!(
        verdicts(&outcomes),
        [("Fails", Verdict::Holds, true, None), ("Completes", Verdict::Violated, false, Some("The state of the rule Completes is not reachable."))]
    );
}

#[test]
fn operation_without_a_result_and_a_failure() {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "results": { "deposit": [] } });

    let error = Model::convert(&Project::open(&project()).unwrap(), "App\\MoneyTransferWorkflow", &options(settings)).err();

    assert_eq!(
        error,
        Some(Error::Project(
            "The operation deposit has no result and no failure. Give the option \"results\": {\"deposit\": [<result>]} or \"failures\": {\"deposit\": [\"<message>\"]}.".into()
        ))
    );
}

fn retries(rule: Value) -> Vec<Outcome> {
    outcomes("App\\Semantics\\RetryLimitWorkflow", json!({ "lostAttempts": 1, "rules": { "Retries": rule } }))
}

#[test]
fn retry_limit_of_a_stub_stops_lost_attempts() {
    let first_call_twice =
        json!({ "and": [{ "equals": [{ "calls": "withdraw" }, { "value": 1 }] }, { "greater": [{ "executed": "withdraw" }, { "value": 1 }] }] });

    assert_eq!(verdicts(&retries(json!({ "never": first_call_twice }))), [("Retries", Verdict::Holds, true, None)]);
}

#[test]
fn retry_limit_in_variables_stops_lost_attempts() {
    let first_call_twice =
        json!({ "and": [{ "equals": [{ "calls": "withdraw" }, { "value": 1 }] }, { "greater": [{ "executed": "withdraw" }, { "value": 1 }] }] });
    let rules = json!({ "Retries": { "never": first_call_twice } });

    let outcomes = outcomes("App\\Semantics\\VariableRetryLimitWorkflow", json!({ "lostAttempts": 1, "rules": rules }));

    assert_eq!(verdicts(&outcomes), [("Retries", Verdict::Holds, true, None)]);
}

#[test]
fn stub_without_a_retry_limit_loses_attempts() {
    let second_call_twice = json!({ "greater": [{ "executed": "withdraw" }, { "value": 2 }] });

    assert_eq!(verdicts(&retries(json!({ "reachable": second_call_twice }))), [("Retries", Verdict::Holds, true, None)]);
}

#[test]
fn case_without_the_signal_agrees_with_the_world() {
    let rules = json!({ "InWorld": { "eventually": "finished" }, "InCase": { "given": { "signals": { "start": [] } }, "eventually": "finished" } });

    let outcomes = outcomes("App\\Semantics\\RunningHandlerWorkflow", json!({ "signals": { "start": [[]] }, "rules": rules }));

    assert_eq!(
        verdicts(&outcomes),
        [
            ("InWorld", Verdict::Violated, false, Some("The rule InWorld is violated.")),
            ("InCase", Verdict::Violated, false, Some("The rule InCase is violated."))
        ]
    );
}

#[test]
fn closed_run_loses_no_attempt() {
    let rule = json!({ "when": { "condition": "finished", "then": { "equals": [{ "executed": "withdraw" }, { "value": 0 }] } } });

    let outcomes = outcomes("App\\Semantics\\OpenActivityWorkflow", json!({ "lostAttempts": 1, "rules": { "NoAttempt": rule } }));

    assert_eq!(verdicts(&outcomes), [("NoAttempt", Verdict::Holds, true, None), ("NoAttemptApplies", Verdict::Holds, true, None)]);
}

#[test]
fn lost_attempt_after_the_end_is_not_a_step() {
    let rule = json!({ "step": { "from": "finished", "to": { "value": false } } });

    let outcomes = outcomes("App\\Semantics\\OpenActivityWorkflow", json!({ "lostAttempts": 1, "rules": { "NoStepAfterTheEnd": rule } }));

    assert_eq!(verdicts(&outcomes), [("NoStepAfterTheEnd", Verdict::Holds, true, None), ("NoStepAfterTheEndApplies", Verdict::Holds, true, None)]);
}

#[test]
fn lost_attempt_is_not_a_workflow_task() {
    let rule = json!({ "step": { "from": { "open": "withdraw" }, "to": { "started": "deposit" } } });

    let outcomes = transfer(json!({ "lostAttempts": 1 }), json!({ "Deposits": rule }));

    assert_eq!(verdicts(&outcomes), [("Deposits", Verdict::Holds, true, None), ("DepositsApplies", Verdict::Holds, true, None)]);
}

#[test]
fn bounded_when_condition_after_the_bound_is_undetermined() {
    let rule = json!({ "when": { "condition": { "completed": "deposit" }, "then": { "status": "completed" } } });

    let outcomes = transfer(json!({ "maxOperations": 1 }), json!({ "Deposits": rule }));

    assert_eq!(
        verdicts(&outcomes)[1],
        (
            "DepositsApplies",
            Verdict::Undetermined,
            false,
            Some("The condition of the rule Deposits never holds before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.")
        )
    );
}

#[test]
fn bounded_when_condition_that_never_holds_is_vacuous() {
    let rule = json!({ "when": { "condition": { "failed": "deposit" }, "then": { "status": "failed" } } });

    let outcomes = transfer(json!({ "maxOperations": 3 }), json!({ "FailedDeposit": rule }));

    assert_eq!(
        verdicts(&outcomes)[1],
        (
            "FailedDepositApplies",
            Verdict::Vacuous,
            false,
            Some(
                "The condition of the rule FailedDeposit never holds: {\"failed\":\"deposit\"}. Give the options that make it hold: \"signals\", \"failures\", \"results\" or \"cancellable\" for more events, or a larger \"maxOperations\"."
            )
        )
    );
}

#[test]
fn bounded_condition_behind_the_first_operation_is_undetermined() {
    let rule = json!({ "leadsTo": { "from": { "started": "deposit" }, "to": { "started": "withdraw" } } });

    let outcomes = transfer(json!({ "maxOperations": 0 }), json!({ "Deposits": rule }));

    assert_eq!(
        verdicts(&outcomes)[1],
        (
            "DepositsApplies",
            Verdict::Undetermined,
            false,
            Some("The condition of the rule Deposits never holds before the bound maxOperations = 0 stopped a run. Give a larger maxOperations.")
        )
    );
}

#[test]
fn bounded_step_from_a_state_after_the_bound_is_undetermined() {
    let rule = json!({ "step": { "from": { "completed": "deposit" }, "to": "finished" } });

    let outcomes = transfer(json!({ "maxOperations": 1 }), json!({ "Deposits": rule }));

    assert_eq!(
        verdicts(&outcomes)[1],
        (
            "DepositsApplies",
            Verdict::Undetermined,
            false,
            Some("The condition of the rule Deposits never holds before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.")
        )
    );
}

#[test]
fn bounded_step_from_a_state_that_never_holds_is_vacuous() {
    let rule = json!({ "step": { "from": { "failed": "deposit" }, "to": "finished" } });

    let outcomes = transfer(json!({ "maxOperations": 3 }), json!({ "FailedDeposit": rule }));

    assert_eq!(
        verdicts(&outcomes)[1],
        (
            "FailedDepositApplies",
            Verdict::Vacuous,
            false,
            Some(
                "The condition of the rule FailedDeposit never holds: {\"failed\":\"deposit\"}. Give the options that make it hold: \"signals\", \"failures\", \"results\" or \"cancellable\" for more events, or a larger \"maxOperations\"."
            )
        )
    );
}

#[test]
fn bounded_goal_that_never_holds_is_vacuous() {
    let outcomes = transfer(json!({ "maxOperations": 3 }), json!({ "FailedDeposit": { "eventually": { "failed": "deposit" } } }));

    assert_eq!(
        verdicts(&outcomes)[1],
        (
            "FailedDepositReaches",
            Verdict::Vacuous,
            false,
            Some(
                "The goal of the rule FailedDeposit never holds: {\"failed\":\"deposit\"}. Give the options that make it hold: \"signals\", \"failures\", \"results\" or \"cancellable\" for more events, or a larger \"maxOperations\"."
            )
        )
    );
}

#[test]
fn failure_has_no_result_path() {
    let rule = json!({ "reachable": { "equals": [{ "result": ["class"] }, { "value": "ActivityFailure" }] } });

    let outcomes = transfer(json!({ "failures": { "deposit": ["closed"] } }), json!({ "FailsInTheActivity": rule }));

    assert_eq!(verdicts(&outcomes), [("FailsInTheActivity", Verdict::Violated, false, Some("The state of the rule FailsInTheActivity is not reachable."))]);
}

#[test]
fn comparison_on_a_missing_path_is_false() {
    let rule = json!({ "always": { "equals": [{ "result": ["class"] }, { "value": "ActivityFailure" }] } });

    let outcomes = transfer(json!({ "failures": { "deposit": ["closed"] } }), json!({ "AlwaysFailed": rule }));

    assert_eq!(verdicts(&outcomes), [("AlwaysFailed", Verdict::Violated, false, Some("The rule AlwaysFailed is violated."))]);
}

#[test]
fn cut_run_stays_in_its_state() {
    let rule = json!({ "step": { "from": { "started": "deposit" }, "to": { "and": [{ "open": "deposit" }, { "status": "running" }] } } });

    let outcomes = transfer(json!({ "maxOperations": 1 }), json!({ "Stays": rule }));

    assert_eq!(
        verdicts(&outcomes),
        [
            (
                "Stays",
                Verdict::Undetermined,
                false,
                Some("The check Stays found no violation before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.")
            ),
            ("StaysApplies", Verdict::Holds, true, None)
        ]
    );
}

const DATA: &str = r#"<?php

namespace Temporary;

final class Data
{
    public int $amount = 7;
}
"#;

const PATHS: &str = r#"<?php

namespace Temporary;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PathsWorkflow
{
    private array $totals = ['amount' => 7];

    private Data $data;

    public function __construct()
    {
        $this->data = new Data();
    }

    #[WorkflowMethod('Paths')]
    public function run()
    {
        return ['amount' => 7, 'outer' => ['inner' => 7], 'list' => [7], 'a-b' => 7];
    }
}
"#;

const OBJECT_RESULT: &str = r#"<?php

namespace Temporary;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ObjectResultWorkflow
{
    #[WorkflowMethod('ObjectResult')]
    public function run()
    {
        return new Data();
    }
}
"#;

fn seven(class: &str, path: Value) -> Vec<Outcome> {
    let test = json!({ "equals": [path, { "value": 7 }] });

    temporary(
        &[("Data", DATA), ("PathsWorkflow", PATHS), ("ObjectResultWorkflow", OBJECT_RESULT)],
        class,
        json!({ "rules": { "Seven": { "reachable": test } } }),
    )
}

#[test]
fn path_into_an_array_with_text_keys() {
    assert_eq!(verdicts(&seven("PathsWorkflow", json!({ "result": ["amount"] }))), [("Seven", Verdict::Holds, true, None)]);
}

#[test]
fn path_into_a_nested_array() {
    assert_eq!(verdicts(&seven("PathsWorkflow", json!({ "result": ["outer", "inner"] }))), [("Seven", Verdict::Holds, true, None)]);
}

#[test]
fn path_into_a_list_by_index() {
    assert_eq!(verdicts(&seven("PathsWorkflow", json!({ "result": ["list", "0"] }))), [("Seven", Verdict::Holds, true, None)]);
}

#[test]
fn path_with_a_key_that_is_not_an_identifier() {
    assert_eq!(verdicts(&seven("PathsWorkflow", json!({ "result": ["a-b"] }))), [("Seven", Verdict::Holds, true, None)]);
}

#[test]
fn path_into_an_object_result() {
    assert_eq!(verdicts(&seven("ObjectResultWorkflow", json!({ "result": ["amount"] }))), [("Seven", Verdict::Holds, true, None)]);
}

#[test]
fn path_into_an_array_property() {
    assert_eq!(verdicts(&seven("PathsWorkflow", json!({ "property": ["totals", "amount"] }))), [("Seven", Verdict::Holds, true, None)]);
}

#[test]
fn path_into_an_object_property() {
    assert_eq!(verdicts(&seven("PathsWorkflow", json!({ "property": ["data", "amount"] }))), [("Seven", Verdict::Holds, true, None)]);
}

#[test]
fn path_that_does_not_exist_is_false() {
    assert_eq!(
        verdicts(&seven("PathsWorkflow", json!({ "result": ["outer", "missing"] }))),
        [("Seven", Verdict::Violated, false, Some("The state of the rule Seven is not reachable."))]
    );
}

#[test]
fn batch_size_zero_is_refused() {
    let mut settings = options(json!({ "arguments": ["A", "B", "ref", 10] }));
    settings.batch_size = 0;

    let error = Model::convert(&Project::open(&project()).unwrap(), "App\\MoneyTransferWorkflow", &settings).err();

    assert_eq!(error, Some(Error::Project("The option batchSize must be 1 or more.".into())));
}

#[test]
fn case_with_batch_size_zero_is_refused() {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "rules": { "Ends": { "given": { "batchSize": 0 }, "eventually": "finished" } } });

    let error = Cases::convert(&Project::open(&project()).unwrap(), "App\\MoneyTransferWorkflow", &options(settings)).err();

    assert_eq!(error, Some(Error::Project("The option batchSize must be 1 or more.".into())));
}

#[test]
fn memory_limit_that_starts_no_checker_gives_the_smallest_limit() {
    let directory = project().join("../../target").join(std::thread::current().name().unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let options = directory.join("options.json");
    let settings = json!({ "arguments": ["user"], "memory": 10, "rules": { "NoPanic": { "never": { "status": "stuck" } } } });
    std::fs::write(&options, settings.to_string()).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .args(["check", "--text"])
        .arg(project())
        .arg("App\\SubscriptionWorkflow")
        .arg(directory.join("output"))
        .arg(options)
        .output()
        .unwrap();

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stdout).unwrap()),
        (
            Some(3),
            "App\\SubscriptionWorkflow
  undetermined  NoPanic: The check stopped at the memory limit of 10 MB before the model checker started. Give a memory limit of at least 256 MB.

1 checks: 0 hold, 0 violated, 1 undetermined, 0 vacuous, 0 errors
"
            .to_string()
        )
    );
}

fn any() -> Value {
    json!({ "any": true })
}

fn batch(settings: Value, rules: Value) -> Vec<Outcome> {
    let mut settings = settings;
    settings["rules"] = rules;

    outcomes("App\\MoneyBatchWorkflow", settings)
}

fn two_references(rules: Value) -> Vec<Outcome> {
    batch(json!({ "arguments": ["bank", 2], "signals": { "withdraw": [["A", "ref-1", 10], ["B", "ref-2", 5]] }, "maxMessages": 2 }), rules)
}

fn withdrawals(reference: &str) -> Value {
    json!({ "name": "withdraw", "arguments": [any(), reference, any()] })
}

fn updates(rules: Value) -> Vec<Outcome> {
    let settings =
        json!({ "updates": { "add": [[2], [0]] }, "maxMessages": 1, "results": { "price": [3, 5] }, "failures": { "price": ["unknown"] }, "rules": rules });

    outcomes("App\\UpdateWorkflow", settings)
}

fn trace(outcome: &Outcome) -> Value {
    serde_json::to_value(&outcome.trace).unwrap()
}

fn start() -> Value {
    json!({ "status": "running", "events": [{ "event": "start" }], "commands": [{ "command": "Ack" }] })
}

fn start_with(arguments: Value) -> Value {
    json!({ "status": "running", "events": [{ "event": "start", "arguments": arguments }], "commands": [{ "command": "Ack" }] })
}

fn withdrawal_signal(id: u64) -> Value {
    json!({
        "status": "running",
        "events": [{ "event": "signal", "message": { "withdraw": ["A", "ref-1", 10] } }],
        "commands": [
            { "args": ["A", "ref-1", 10], "at": ["workflows/MoneyBatchWorkflow.php:44"], "command": "ExecuteActivity", "id": id, "name": "withdraw", "wait": false },
            { "command": "Ack" }
        ]
    })
}

fn accepted_addition() -> Value {
    json!({
        "status": "running",
        "events": [{ "event": "update", "message": { "add": [2] }, "update": "update-1" }],
        "commands": [
            { "command": "UpdateValidated", "update": "update-1" },
            { "args": [0], "at": ["workflows/UpdateWorkflow.php:36"], "command": "ExecuteActivity", "id": 1, "name": "price", "wait": false },
            { "args": [1], "at": ["workflows/UpdateWorkflow.php:36"], "command": "ExecuteActivity", "id": 2, "name": "price", "wait": false }
        ]
    })
}

fn priced(id: u64, price: u64, commands: Value) -> Value {
    let status = if commands == json!([]) { "running" } else { "completed" };

    json!({ "status": status, "events": [{ "event": "reply", "id": id, "ok": true, "value": price }], "commands": commands })
}

fn total(result: u64) -> Value {
    json!([
        { "command": "UpdateCompleted", "result": result, "update": "update-1" },
        { "at": ["workflows/UpdateWorkflow.php:28"], "command": "CompleteWorkflow", "id": 3, "result": result }
    ])
}

#[test]
fn call_with_arguments_is_one_operation() {
    let price = |arguments: Value| json!({ "name": "price", "arguments": arguments });
    let rule = json!({ "never": { "and": [{ "completed": price(json!([0])) }, { "failed": price(json!([0])) }] } });

    assert_eq!(verdicts(&updates(json!({ "OnePriceOneOutcome": rule }))), [("OnePriceOneOutcome", Verdict::Holds, true, None)]);
}

#[test]
fn second_withdrawal_with_one_reference_breaks_the_rule() {
    let more_than_one = |reference: &str| json!({ "greater": [{ "calls": withdrawals(reference) }, { "value": 1 }] });
    let rule = json!({ "never": { "or": [more_than_one("ref-1"), more_than_one("ref-2")] } });

    let outcomes = two_references(json!({ "OneWithdrawalForEachReference": rule }));

    assert_eq!(
        (verdicts(&outcomes), trace(&outcomes[0])),
        (
            vec![("OneWithdrawalForEachReference", Verdict::Violated, false, Some("The rule OneWithdrawalForEachReference is violated."))],
            json!([start_with(json!(["bank", 2])), withdrawal_signal(1), withdrawal_signal(2)])
        )
    );
}

#[test]
fn any_argument_fits_a_side_effect_value() {
    let rule = json!({ "when": { "condition": { "started": "deposit" }, "then": { "calledWith": { "name": "deposit", "arguments": ["bank", any(), 10] } } } });
    let settings = json!({ "arguments": ["bank", 1], "signals": { "withdraw": [["A", "ref-1", 10]] } });

    assert_eq!(
        verdicts(&batch(settings, json!({ "DepositGetsTheBalance": rule }))),
        [("DepositGetsTheBalance", Verdict::Holds, true, None), ("DepositGetsTheBalanceApplies", Verdict::Holds, true, None)]
    );
}

#[test]
fn exact_argument_on_a_side_effect_value_stops_the_model() {
    let rule = json!({ "never": { "started": { "name": "deposit", "arguments": ["bank", 0, any()] } } });
    let settings = json!({ "arguments": ["bank", 1], "signals": { "withdraw": [["A", "ref-1", 10]] }, "rules": { "ExactReference": rule } });
    let cases = Cases::convert(&Project::open(&project()).unwrap(), "App\\MoneyBatchWorkflow", &options(settings)).unwrap();

    let outcomes = attempted(|directory| cases.check(directory)).unwrap();

    assert_eq!(
        verdicts(&outcomes),
        [(
            "ExactReference",
            Verdict::Error,
            false,
            Some(
                "The rule ExactReference compares a value that the model does not know: the arguments [\"bank\",0,{\"any\":true}] of deposit. The value comes from `$referenceId = yield Workflow::sideEffect(static fn() => \\random_int(1, 1000));` in MoneyBatchWorkflow.php:33."
            )
        )]
    );
}

#[test]
fn second_signal_with_one_reference_doubles_the_balance() {
    let rule = json!({ "when": { "condition": { "started": "deposit" }, "then": { "calledWith": { "name": "deposit", "arguments": ["bank", any(), 15] } } } });

    let outcomes = two_references(json!({ "DepositGetsTheBalance": rule }));

    let deposit = json!({
        "status": "running",
        "events": [{ "event": "reply", "id": 2, "ok": true, "value": null }],
        "commands": [
            { "at": ["workflows/MoneyBatchWorkflow.php:33"], "command": "SideEffect", "id": 3, "value": { "constant": "Opaque" } },
            { "args": ["bank", { "constant": "Opaque" }, 20], "at": ["workflows/MoneyBatchWorkflow.php:34"], "command": "ExecuteActivity", "id": 4, "name": "deposit", "wait": false }
        ]
    });
    let withdrawn = json!({ "status": "running", "events": [{ "event": "reply", "id": 1, "ok": true, "value": null }], "commands": [] });
    assert_eq!(
        (verdicts(&outcomes)[0], trace(&outcomes[0])),
        (
            ("DepositGetsTheBalance", Verdict::Violated, false, Some("The rule DepositGetsTheBalance is violated.")),
            json!([start_with(json!(["bank", 2])), withdrawal_signal(1), withdrawal_signal(2), withdrawn, deposit])
        )
    );
}

#[test]
fn signals_are_counted_by_arguments() {
    let one_signal_of_the_first_reference =
        json!({ "and": [{ "equals": [{ "received": withdrawals("ref-1") }, { "value": 1 }] }, { "equals": [{ "received": "withdraw" }, { "value": 1 }] }] });
    let rule = json!({ "never": { "and": [one_signal_of_the_first_reference, { "started": withdrawals("ref-2") }] } });

    assert_eq!(verdicts(&two_references(json!({ "OnlyTheSignalledReference": rule }))), [("OnlyTheSignalledReference", Verdict::Holds, true, None)]);
}

#[test]
fn two_signals_with_one_reference_give_two_withdrawals() {
    let rule = json!({ "never": { "and": [{ "equals": [{ "received": withdrawals("ref-1") }, { "value": 2 }] }, { "greater": [{ "calls": "withdraw" }, { "value": 1 }] }] } });

    let outcomes = two_references(json!({ "TwoSignalsOneWithdrawal": rule }));

    assert_eq!(
        (verdicts(&outcomes), trace(&outcomes[0])),
        (
            vec![("TwoSignalsOneWithdrawal", Verdict::Violated, false, Some("The rule TwoSignalsOneWithdrawal is violated."))],
            json!([start_with(json!(["bank", 2])), withdrawal_signal(1), withdrawal_signal(2)])
        )
    );
}

#[test]
fn start_with_arguments_is_not_answered_by_the_name() {
    let rules = json!({
        "Deposit": { "reachable": { "started": "deposit" } },
        "Withdrawal": { "reachable": { "started": "withdraw" } },
        "ThirdReference": { "reachable": { "started": withdrawals("ref-3") } }
    });

    let outcomes = two_references(rules);

    assert_eq!(
        verdicts(&outcomes),
        [
            ("Deposit", Verdict::Holds, true, None),
            ("Withdrawal", Verdict::Holds, true, None),
            ("ThirdReference", Verdict::Violated, false, Some("The state of the rule ThirdReference is not reachable."))
        ]
    );
}

#[test]
fn ghost_state_of_signal_arguments() {
    let distinct = |rules: Value| {
        let settings =
            json!({ "arguments": ["bank", 2], "signals": { "withdraw": [["A", "ref-1", 10], ["B", "ref-2", 5]] }, "maxMessages": 2, "rules": rules });
        specification("App\\MoneyBatchWorkflow", &options(settings)).check()["distinct"].clone()
    };

    let without = distinct(json!({ "Ends": { "eventually": "finished" } }));
    let with = distinct(json!({ "Signalled": { "reachable": { "equals": [{ "received": withdrawals("ref-1") }, { "value": 2 }] } } }));

    assert_eq!((without, with), (json!(36), json!(36)));
}

#[test]
fn rejected_update_is_not_accepted() {
    let rule = json!({ "always": { "equals": [{ "acceptedUpdates": { "name": "add", "arguments": [0] } }, { "value": 0 }] } });

    assert_eq!(verdicts(&updates(json!({ "ZeroIsNeverAccepted": rule }))), [("ZeroIsNeverAccepted", Verdict::Holds, true, None)]);
}

#[test]
fn validator_rejects_the_update() {
    let rule = json!({ "never": { "equals": [{ "rejectedUpdates": { "name": "add", "arguments": [0] } }, { "value": 1 }] } });

    let outcomes = updates(json!({ "NeverRejected": rule }));

    let rejected = json!({
        "status": "running",
        "events": [{ "event": "update", "message": { "add": [0] }, "update": "update-1" }],
        "commands": [{
            "command": "UpdateValidated",
            "failure": { "class": "ApplicationFailure", "message": "InvalidAmount: The amount must be positive\n\nnonRetryable=true", "previous": null },
            "update": "update-1"
        }]
    });
    assert_eq!(
        (verdicts(&outcomes), trace(&outcomes[0])),
        (vec![("NeverRejected", Verdict::Violated, false, Some("The rule NeverRejected is violated."))], json!([start(), rejected]))
    );
}

#[test]
fn update_completes() {
    let rule = json!({ "never": { "greater": [{ "completedUpdates": "add" }, { "value": 0 }] } });

    let outcomes = updates(json!({ "NeverCompletes": rule }));

    assert_eq!(
        (verdicts(&outcomes), trace(&outcomes[0])),
        (
            vec![("NeverCompletes", Verdict::Violated, false, Some("The rule NeverCompletes is violated."))],
            json!([start(), accepted_addition(), priced(1, 3, json!([])), priced(2, 3, total(12))])
        )
    );
}

#[test]
fn failed_price_fails_the_update() {
    let rule = json!({ "reachable": { "equals": [{ "failedUpdates": { "name": "add", "arguments": [2] } }, { "value": 1 }] } });

    assert_eq!(verdicts(&updates(json!({ "UpdateFails": rule }))), [("UpdateFails", Verdict::Holds, true, None)]);
}

#[test]
fn update_result_is_reachable() {
    let rule = json!({ "reachable": { "equals": [{ "updateResults": { "name": "add", "arguments": [2], "result": 16 } }, { "value": 1 }] } });

    assert_eq!(verdicts(&updates(json!({ "Sixteen": rule }))), [("Sixteen", Verdict::Holds, true, None)]);
}

#[test]
fn update_result_breaks_the_rule() {
    let rule = json!({ "never": { "greater": [{ "updateResults": { "name": "add", "result": 20 } }, { "value": 0 }] } });

    let outcomes = updates(json!({ "NeverTwenty": rule }));

    assert_eq!(
        (verdicts(&outcomes), trace(&outcomes[0])),
        (
            vec![("NeverTwenty", Verdict::Violated, false, Some("The rule NeverTwenty is violated."))],
            json!([start(), accepted_addition(), priced(1, 5, json!([])), priced(2, 5, total(20))])
        )
    );
}

#[test]
fn ghost_state_of_update_outcomes() {
    let distinct = |rules: Value| {
        let settings =
            json!({ "updates": { "add": [[2], [0]] }, "maxMessages": 1, "results": { "price": [3, 5] }, "failures": { "price": ["unknown"] }, "rules": rules });
        specification("App\\UpdateWorkflow", &options(settings)).check()["distinct"].clone()
    };

    let without = distinct(json!({ "Ends": { "eventually": "finished" } }));
    let with = distinct(json!({ "Rejected": { "reachable": { "equals": [{ "rejectedUpdates": "add" }, { "value": 1 }] } } }));

    assert_eq!((without, with), (json!(28), json!(28)));
}

#[test]
fn update_that_the_workflow_does_not_have() {
    let error = convert(json!({ "Stops": { "reachable": { "equals": [{ "acceptedUpdates": "stop" }, { "value": 1 }] } } }));

    assert_eq!(error, Some(Error::Project("The workflow has no update stop in the rule Stops. Change or remove stop.".into())));
}

#[test]
fn result_is_one_of_the_totals() {
    let rule = json!({ "when": { "condition": { "status": "completed" }, "then": { "oneOf": [{ "result": [] }, { "value": 12 }, { "value": 16 }, { "value": 20 }] } } });

    assert_eq!(
        verdicts(&updates(json!({ "KnownTotal": rule }))),
        [("KnownTotal", Verdict::Holds, true, None), ("KnownTotalApplies", Verdict::Holds, true, None)]
    );
}

#[test]
fn result_that_is_not_one_of_the_values_breaks_the_rule() {
    let rule = json!({ "when": { "condition": { "status": "completed" }, "then": { "oneOf": [{ "result": [] }, { "value": 12 }, { "value": 16 }] } } });

    let outcomes = updates(json!({ "SmallTotal": rule }));

    assert_eq!(
        (verdicts(&outcomes)[0], trace(&outcomes[0])),
        (
            ("SmallTotal", Verdict::Violated, false, Some("The rule SmallTotal is violated.")),
            json!([start(), accepted_addition(), priced(1, 5, json!([])), priced(2, 5, total(20))])
        )
    );
}

const BASKET: &str = r#"<?php

namespace Temporary;

final class Basket
{
    public string $owner = 'Ann';
}
"#;

const NESTED: &str = r#"<?php

namespace Temporary;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedWorkflow
{
    private ?Basket $basket = null;

    #[WorkflowMethod('Nested')]
    public function run()
    {
        $this->basket = new Basket();

        return ['basket' => $this->basket, 'sum' => 7];
    }
}
"#;

fn nested(test: Value) -> Vec<Outcome> {
    temporary(&[("Basket", BASKET), ("NestedWorkflow", NESTED)], "NestedWorkflow", json!({ "rules": { "Nested": { "reachable": test } } }))
}

#[test]
fn path_through_an_object_in_the_result() {
    let outcomes = nested(json!({ "equals": [{ "result": ["basket", "owner"] }, { "value": "Ann" }] }));

    assert_eq!(verdicts(&outcomes), [("Nested", Verdict::Holds, true, None)]);
}

#[test]
fn path_into_a_number_is_false() {
    let outcomes = nested(json!({ "equals": [{ "result": ["sum", "owner"] }, { "value": "Ann" }] }));

    assert_eq!(verdicts(&outcomes), [("Nested", Verdict::Violated, false, Some("The state of the rule Nested is not reachable."))]);
}

#[test]
fn property_that_the_class_of_a_property_does_not_declare() {
    let rules = json!({ "Colour": { "never": { "equals": [{ "property": ["basket", "colour"] }, { "value": 1 }] } } });

    let error = Model::convert(&Project::open(&project()).unwrap(), "App\\Run\\ShapesWorkflow", &options(json!({ "rules": rules }))).err();

    assert_eq!(
        error,
        Some(Error::Project("The workflow has no property colour in the rule Colour. Change or remove colour. Available names: items, owner.".into()))
    );
}

#[test]
fn raw_invariant_trace() {
    let checks = outcomes("App\\SumWorkflow", json!({"invariants":{"NotDone":"Status /= \"completed\""}}));
    assert_eq!(
        json!(checks),
        json!([{
            "rule":"NotDone","check":"NotDone","passed":false,"verdict":"violated","message":"The formula NotDone is violated.",
            "trace":[{"status":"completed","events":[{"event":"start"}],"commands":[{"id":1,"command":"CompleteWorkflow","result":2,"at":["workflows/SumWorkflow.php:16"]},{"command":"Ack"}]}]
        }])
    );
}

#[test]
fn raw_invariant_holds() {
    let checks = outcomes("App\\SumWorkflow", json!({"invariants":{"Always":"TRUE"}}));
    assert_eq!(json!(checks), json!([{"rule":"Always","check":"Always","passed":true,"verdict":"holds","message":null,"trace":[]}]));
}

#[test]
fn raw_property_violated() {
    let checks = outcomes("App\\SumWorkflow", json!({"properties":{"Never":"FALSE"}}));
    assert_eq!(
        json!(checks),
        json!([{"rule":"Never","check":"Never","passed":false,"verdict":"violated","message":"The formula Never is violated.","trace":[]}])
    );
}

#[test]
fn raw_formulas_and_rules() {
    let checks = outcomes(
        "App\\SumWorkflow",
        json!({
            "rules":{"Safe":{"never":{"status":"stuck"}}},"invariants":{"Never":"FALSE"},"properties":{"Always":"[]TRUE"}
        }),
    );
    assert_eq!(
        checks.iter().map(|c| (c.rule.as_str(), c.verdict)).collect::<Vec<_>>(),
        [("Safe", Verdict::Holds), ("Never", Verdict::Violated), ("Always", Verdict::Holds)]
    );
}

fn command(project: &Path, class: &str, settings: Value, config: &str, action: &str) -> Vec<(String, String, Value)> {
    let directory = twa::temp_directory("command").unwrap();
    std::fs::create_dir_all(directory.join("bin")).unwrap();
    let path = std::env::var("PATH").unwrap();
    let everystate = std::env::split_paths(&path).map(|directory| directory.join("everystate")).find(|file| file.is_file()).unwrap();
    let checker = directory.join("bin/everystate");
    std::fs::write(
        &checker,
        format!(
            "#!/bin/sh\nif [ \"$1\" = -version ]; then exit 0; fi\nif [ \"$5\" = \"{config}\" ]; then {action}; fi\nexec '{}' \"$@\"\n",
            everystate.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&checker, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    std::fs::write(directory.join("options.json"), settings.to_string()).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_twa"))
        .arg("check")
        .arg(project)
        .arg(class)
        .arg(directory.join("model"))
        .arg(directory.join("options.json"))
        .env("PATH", format!("{}:{path}", directory.join("bin").display()))
        .stdout(std::fs::File::create(directory.join("outcomes.json")).unwrap())
        .process_group(0)
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(300);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > deadline {
            Command::new("kill").args(["-9", &format!("-{}", child.id())]).status().unwrap();
            std::fs::remove_dir_all(&directory).unwrap();
            panic!("The check did not end in 300 seconds");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let outcomes: Vec<Value> = serde_json::from_slice(&std::fs::read(directory.join("outcomes.json")).unwrap()).unwrap();
    std::fs::remove_dir_all(&directory).unwrap();

    outcomes
        .into_iter()
        .map(|outcome| (outcome["check"].as_str().unwrap().into(), outcome["verdict"].as_str().unwrap().into(), outcome["message"].clone()))
        .collect()
}

fn verdict(check: &str, verdict: &str, message: Value) -> (String, String, Value) {
    (check.into(), verdict.into(), message)
}

const ENDLESS: &str = r#"<?php

namespace Temporary;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[ActivityInterface]
interface Letters
{
    public function a(): void;

    public function b(): void;

    public function c(): void;
}

#[WorkflowInterface]
final class EndlessWorkflow
{
    #[WorkflowMethod]
    public function run(string $letter)
    {
        $letters = Workflow::newActivityStub(Letters::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        if ($letter === 'a') {
            yield $letters->a();
        } elseif ($letter === 'b') {
            yield $letters->b();
        } else {
            yield $letters->c();
        }
        while (true) {
            yield Workflow::timer(1);
        }
    }
}
"#;

#[test]
fn operation_starts_on_a_model_without_an_end_give_verdicts() {
    let directory = twa::temp_directory("endless").unwrap();
    std::fs::create_dir_all(directory.join("src")).unwrap();
    std::fs::write(directory.join("composer.json"), r#"{"autoload": {"psr-4": {"Temporary\\": "src"}}}"#).unwrap();
    std::fs::write(directory.join("src/EndlessWorkflow.php"), ENDLESS).unwrap();
    std::os::unix::fs::symlink(project().join("vendor"), directory.join("vendor")).unwrap();
    let settings = json!({
        "arguments": { "first": ["a"], "second": ["b"], "third": ["c"] },
        "rules": {
            "StartsA": { "reachable": { "started": "a" } },
            "StartsB": { "reachable": { "started": "b" } },
            "StartsC": { "reachable": { "started": "c" } }
        }
    });

    let outcomes = command(&directory, "Temporary\\EndlessWorkflow", settings, "", "true");
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!(outcomes, [verdict("StartsA", "holds", Value::Null), verdict("StartsB", "holds", Value::Null), verdict("StartsC", "holds", Value::Null)]);
}

#[test]
fn group_at_the_memory_limit_checks_each_invariant_alone() {
    let settings = json!({
        "arguments": ["A", "B", "ref", 10],
        "memory": 1000,
        "rules": { "NoPanic": { "never": { "status": "stuck" } }, "NeverFails": { "never": { "status": "failed" } } }
    });

    let outcomes = command(&project(), "App\\MoneyTransferWorkflow", settings, "checks-that-hold.cfg", OUT_OF_MEMORY);

    assert_eq!(outcomes, [verdict("NoPanic", "holds", Value::Null), verdict("NeverFails", "holds", Value::Null)]);
}

#[test]
fn checker_error_with_the_exit_status_of_a_memory_error_is_an_error() {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "rules": { "NoPanic": { "never": { "status": "stuck" } } } });
    let action = "echo '{\"status\":\"error\",\"message\":\"Overflow when computing 2147483647+1\"}'; exit 255";

    let outcomes = command(&project(), "App\\MoneyTransferWorkflow", settings, "NoPanic.cfg", action);

    assert_eq!(
        outcomes,
        [verdict(
            "NoPanic",
            "error",
            json!(
                "The check NoPanic of the rule NoPanic stops with an error: Overflow when computing 2147483647+1\nThis is an error of the model checker. Report it together with the workflow and the options."
            )
        )]
    );
}

#[test]
fn single_run_at_the_memory_limit_after_the_group_starts_no_other_full_search() {
    let settings = json!({
        "arguments": ["A", "B", "ref", 10],
        "memory": 1000,
        "rules": { "NoPanic": { "never": { "status": "stuck" } }, "NeverFails": { "never": { "status": "failed" } } }
    });
    let action = format!("{OUT_OF_MEMORY}; elif [ \"$7\" = -simulate ]; then {OUT_OF_MEMORY}; elif [ \"$5\" = NoPanic.cfg ]; then {OUT_OF_MEMORY}");

    let outcomes = command(&project(), "App\\MoneyTransferWorkflow", settings, "checks-that-hold.cfg", &action);

    let memory = json!("The check stopped at the memory limit of 1000 MB. Give the option maxOperations or a smaller world.");
    assert_eq!(outcomes, [verdict("NoPanic", "undetermined", memory.clone()), verdict("NeverFails", "undetermined", memory)]);
}

#[test]
fn group_at_the_time_limit_starts_no_single_run() {
    let settings = json!({
        "seconds": 1,
        "rules": { "NoPanic": { "never": { "status": "stuck" } }, "NeverFails": { "never": { "status": "failed" } } }
    });
    let action = format!("true; elif [ \"$7\" = -simulate ]; then exec sleep 3600; else {OUT_OF_MEMORY}");

    let outcomes = command(&project(), "App\\Defects\\EndlessTimerWorkflow", settings, "checks-that-hold.cfg", &action);

    let time = json!("The check stopped at the time limit of 1 seconds. Give the option maxOperations or a smaller world.");
    assert_eq!(outcomes, [verdict("NoPanic", "undetermined", time.clone()), verdict("NeverFails", "undetermined", time)]);
}

#[test]
fn cut_search_at_the_memory_limit_gives_the_memory_message() {
    let settings = json!({
        "arguments": ["A", "B", "ref", 10],
        "maxOperations": 3,
        "memory": 1000,
        "rules": {
            "FailedDeposit": { "when": { "condition": { "failed": "deposit" }, "then": { "status": "failed" } } },
            "FailedWithdraw": { "when": { "condition": { "failed": "withdraw" }, "then": { "status": "failed" } } }
        }
    });

    let outcomes = command(&project(), "App\\MoneyTransferWorkflow", settings, "BeforeTheBound.cfg", OUT_OF_MEMORY);

    let memory = json!("The check stopped at the memory limit of 1000 MB. Give the option maxOperations or a smaller world.");
    assert_eq!(
        outcomes,
        [
            verdict("FailedDeposit", "undetermined", memory.clone()),
            verdict("FailedDepositApplies", "undetermined", memory.clone()),
            verdict("FailedWithdraw", "undetermined", memory.clone()),
            verdict("FailedWithdrawApplies", "undetermined", memory)
        ]
    );
}

#[test]
fn raw_memory_minimum() {
    let error = serde_json::from_value::<twa::ModelOptions>(json!({"memory":1})).unwrap_err();
    assert_eq!(error.to_string(), r#"The option "memory" must be an integer from 2 to 1048576 MB. Example: {"memory": 1024}."#);
}

fn version_check(body: &str, condition: Value) {
    let source = format!(
        r#"<?php
namespace Temporary;

use Temporal\Workflow;
use Temporal\Activity\ActivityOptions;

#[Workflow\WorkflowInterface]
final class Versions
{{
    #[Workflow\WorkflowMethod('Versions')]
    public function run()
    {{
        $v = yield Workflow::getVersion('one', Workflow::DEFAULT_VERSION, 2);
        $w = yield Workflow::getVersion('two', 0, 3);
        {body}
    }}
}}
"#
    );
    let checks = temporary(&[("Versions", &source)], "Versions", json!({ "rules": { "Expected": { "reachable": condition } } }));
    assert_eq!(verdicts(&checks), [("Expected", Verdict::Holds, true, None)]);
}

fn version_result(body: &str) {
    version_check(body, json!({ "equals": [{ "result": [] }, { "value": true }] }));
}

#[test]
fn version_and() {
    version_result("if ($v === 2 && $w === 3) { return true; } return false;");
}

#[test]
fn version_or() {
    version_result("return $v === 1 || $w === 3;");
}

#[test]
fn version_not() {
    version_result("return !($v === 1);");
}

#[test]
fn version_ternary() {
    version_result("return $v === 2 ? $w === 3 : false;");
}

#[test]
fn version_match() {
    version_result("return match ($v) { 2 => $w === 3, default => false };");
}

#[test]
fn version_switch() {
    version_result("switch ($v + $w) { case 5: return true; default: return false; }");
}

#[test]
fn version_comparison() {
    version_result("$less = $v < $w; return $less;");
}

#[test]
fn version_activity_argument() {
    version_check(
        "yield Workflow::executeActivity('claim', [$v, $w], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');",
        json!({ "calledWith": { "name": "claim", "arguments": [2, 3] } }),
    );
}

#[test]
fn cover_report_without_a_state_falls_back_to_one_check_per_run() {
    let settings = json!({
        "arguments": ["A", "B", "ref", 10],
        "rules": { "Withdraws": { "reachable": { "started": "withdraw" } }, "Deposits": { "reachable": { "started": "deposit" } } }
    });

    let report = r#"{"status":"invariant","name":"Started_Cover","trace":[{}]}"#;
    let outcomes = command(&project(), "App\\MoneyTransferWorkflow", settings, "Started_Cover.cfg", &format!("echo '{report}'; exit 12"));

    assert_eq!(outcomes, [verdict("Withdraws", "holds", Value::Null), verdict("Deposits", "holds", Value::Null)]);
}

#[test]
fn checker_limit_is_under_the_budget_by_more_than_the_reserve() {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "rules": { "NoPanic": { "never": { "status": "stuck" } } } });
    let directory = twa::temp_directory("limit").unwrap();
    let limit = directory.join("limit");

    let outcomes = command(&project(), "App\\MoneyTransferWorkflow", settings, "NoPanic.cfg", &format!("echo \"$6\" > '{}'", limit.display()));

    let argument = std::fs::read_to_string(&limit).unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
    let megabytes: u32 = argument.trim().strip_prefix("-Xmx").and_then(|value| value.strip_suffix('m')).unwrap().parse().unwrap();
    assert_eq!((outcomes, 1024 - megabytes > 128), (vec![verdict("NoPanic", "holds", Value::Null)], true));
}

#[test]
fn search_runs_with_one_worker() {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "rules": { "NoPanic": { "never": { "status": "stuck" } } } });

    let action = format!("if [ \"$3\" = auto ]; then {OUT_OF_MEMORY}; fi");
    let outcomes = command(&project(), "App\\MoneyTransferWorkflow", settings, "NoPanic.cfg", &action);

    assert_eq!(outcomes, [verdict("NoPanic", "holds", Value::Null)]);
}

fn check_code(settings: Value) -> Option<i32> {
    let directory = project().join("../../target").join(std::thread::current().name().unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let options = directory.join("options.json");
    std::fs::write(&options, settings.to_string()).unwrap();
    Command::new(env!("CARGO_BIN_EXE_twa"))
        .arg("check")
        .arg(project())
        .arg("App\\MoneyTransferWorkflow")
        .arg(directory)
        .arg(options)
        .output()
        .unwrap()
        .status
        .code()
}

#[test]
fn exit_code_for_vacuous_check() {
    assert_eq!(check_code(json!({"rules":{"R":{"when":{"condition":{"failed":"deposit"},"then":"finished"}}}})), Some(1));
}

#[test]
fn exit_code_for_invalid_options() {
    assert_eq!(check_code(json!({"batchSize":0})), Some(2));
}

#[test]
fn exit_code_for_undetermined_check() {
    assert_eq!(check_code(json!({"maxOperations":1,"rules":{"Goal":{"eventually":{"status":"completed"}}}})), Some(3));
}

#[test]
fn exit_code_for_a_check_without_a_violation_before_the_bound() {
    assert_eq!(check_code(json!({"maxOperations":1,"rules":{"NeverFails":{"never":{"status":"failed"}}}})), Some(3));
}

fn unknown_time(settings: Value) -> (Option<i32>, Value) {
    let directory = project().join("../../target").join(std::thread::current().name().unwrap());
    std::fs::create_dir_all(&directory).unwrap();
    let options = directory.join("options.json");
    std::fs::write(&options, settings.to_string()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_twa"))
        .arg("check")
        .arg(project())
        .arg("App\\Defects\\UnknownTimeWorkflow")
        .arg(directory.join("model"))
        .arg(options)
        .output()
        .unwrap();

    (output.status.code(), serde_json::from_slice(&output.stdout).unwrap())
}

fn seconds_of_now() -> Value {
    json!([{ "call": "DateTimeInterface::getTimestamp()", "file": "workflows/Defects/UnknownTimeWorkflow.php", "line": 19 }])
}

fn compares_time() -> Value {
    json!({
        "class": "App\\Defects\\UnknownTimeWorkflow", "rule": "ComparesTime", "check": "ComparesTime", "passed": false, "verdict": "error",
        "message": "The rule ComparesTime compares a value that the model does not know: {\"property\":[\"time\"]}. The value comes from `$this->time = Workflow::now()->getTimestamp();` in UnknownTimeWorkflow.php:19.", "trace": [], "libraryCalls": seconds_of_now()
    })
}

#[test]
fn error_of_one_rule_keeps_the_violation_of_another_rule() {
    let rules = json!({"NeverCompletes": {"never": {"status": "completed"}}, "ComparesTime": {"never": {"equals": [{"property": ["time"]}, {"value": 5}]}}});
    let violated = json!({
        "class": "App\\Defects\\UnknownTimeWorkflow", "rule": "NeverCompletes", "check": "NeverCompletes", "passed": false, "verdict": "violated",
        "message": "The rule NeverCompletes is violated.", "values": ["status = completed"],
        "trace": [
            {
                "status": "running", "events": [{"event": "start"}],
                "commands": [
                    {"at": ["workflows/Defects/UnknownTimeWorkflow.php:20"], "command": "NewTimer", "id": 1, "milliseconds": 0, "seconds": 1},
                    {"command": "Ack"}
                ]
            },
            {
                "status": "completed", "events": [{"event": "reply", "id": 1, "ok": true, "value": []}],
                "commands": [{"at": ["workflows/Defects/UnknownTimeWorkflow.php:22"], "command": "CompleteWorkflow", "id": 2, "result": 1}]
            }
        ], "libraryCalls": seconds_of_now()
    });

    assert_eq!(unknown_time(json!({"rules": rules})), (Some(1), json!([violated, compares_time()])));
}

#[test]
fn exit_code_for_an_error_of_one_rule() {
    let rules = json!({"ComparesTime": {"never": {"equals": [{"property": ["time"]}, {"value": 5}]}}});

    assert_eq!(unknown_time(json!({"rules": rules})), (Some(2), json!([compares_time()])));
}

#[test]
fn exit_code_for_an_error_with_an_undetermined_check() {
    let rules = json!({"NeverFails": {"never": {"status": "failed"}}, "ComparesTime": {"never": {"equals": [{"property": ["time"]}, {"value": 5}]}}});
    let undetermined = json!({
        "class": "App\\Defects\\UnknownTimeWorkflow", "rule": "NeverFails", "check": "NeverFails", "passed": false, "verdict": "undetermined",
        "message": "The check NeverFails found no violation before the bound maxOperations = 0 stopped a run. Give a larger maxOperations.",
        "trace": [], "libraryCalls": seconds_of_now()
    });

    assert_eq!(unknown_time(json!({"maxOperations": 0, "rules": rules})), (Some(2), json!([undetermined, compares_time()])));
}

#[test]
fn exit_code_for_violation_with_undetermined_check() {
    assert_eq!(check_code(json!({"maxOperations":1,"rules":{"Goal":{"eventually":{"status":"completed"}},"Stop":{"never":{"started":"withdraw"}}}})), Some(1));
}

fn explained(rule: Value) -> (Option<String>, Vec<String>, Option<Value>) {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "failures": { "deposit": ["closed"] }, "rules": { "Rule": rule } });
    let outcome = outcomes("App\\MoneyTransferWorkflow", settings).remove(0);

    (outcome.message, outcome.values, outcome.unreached)
}

#[test]
fn violated_always_rule_shows_its_values() {
    assert_eq!(
        explained(json!({ "always": { "equals": [{ "executed": "deposit" }, { "value": 0 }] } })),
        (Some("The rule Rule is violated.".into()), vec!["executed(deposit) = 1".into()], None)
    );
}

#[test]
fn violated_when_rule_shows_its_values() {
    assert_eq!(
        explained(json!({ "when": { "condition": "finished", "then": { "equals": [{ "executed": "deposit" }, { "value": 1 }] } } })),
        (Some("The rule Rule is violated.".into()), vec!["finished = true".into(), "executed(deposit) = 0".into()], None)
    );
}

#[test]
fn violated_step_rule_shows_its_values() {
    assert_eq!(
        explained(json!({ "step": { "from": { "started": "deposit" }, "to": { "completed": "deposit" } } })),
        (Some("The rule Rule is violated.".into()), vec!["started(deposit) = true".into(), "completed(deposit) = false".into()], None)
    );
}

#[test]
fn unreachable_rule_names_its_part() {
    assert_eq!(
        explained(json!({ "reachable": { "status": "cancelled" } })),
        (Some("The state of the rule Rule is not reachable.".into()), vec![], Some(json!({ "status": "cancelled" })))
    );
}

#[test]
fn violated_leads_to_rule_names_its_goal() {
    assert_eq!(
        explained(json!({ "leadsTo": { "from": { "completed": "withdraw" }, "to": { "completed": "deposit" } } })),
        (
            Some("The rule Rule is violated.".into()),
            vec!["completed(withdraw) = true".into(), "completed(deposit) = false".into()],
            Some(json!({ "completed": "deposit" }))
        )
    );
}

#[test]
fn result_of_a_failed_run_is_unknown() {
    assert_eq!(
        explained(json!({ "never": { "or": [{ "status": "failed" }, { "equals": [{ "result": [] }, { "value": "x" }] }] } })),
        (Some("The rule Rule is violated.".into()), vec!["status = failed".into(), "result = unknown".into()], None)
    );
}
