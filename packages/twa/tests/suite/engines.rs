use crate::branches::check_both_answers;
use crate::support::{assumed, options, project, specification};
use indexmap::IndexMap;
use serde_json::{Value, json};
use twa::oracle::{self, PATHS, explore};
use twa::{Error, Outcome, Project, Verdict};

const OWN_PROCESS: &str = "TWA_TEST_OWN_PROCESS";
const TRANSFER: &str = "App\\MoneyTransferWorkflow";
const KEY_ORDER: &str = "App\\Run\\KeyOrderWorkflow";
const TUPLES: &str = "App\\ContinueAsNewWorkflow";

pub fn checked(class: &str, settings: &Value, engine: &str) -> Result<Vec<Outcome>, Error> {
    let project = Project::open(&project()).unwrap();
    let options = options(settings.clone());
    if engine == "run" {
        return oracle::run(&project, class, &options, PATHS);
    }
    let directory = twa::temp_directory("engines").unwrap();
    let outcomes = twa::check(&project, class, &options, &directory);
    if directory.exists() {
        std::fs::remove_dir_all(&directory).unwrap();
    }

    outcomes
}

pub fn compare(class: &str, settings: Value, differences: &[&str]) {
    let verdicts = |engine: &str| -> IndexMap<String, (Verdict, bool, Option<String>)> {
        let outcomes = checked(class, &settings, engine).unwrap();
        outcomes.into_iter().map(|outcome| (outcome.check, (outcome.verdict, outcome.passed, outcome.message))).collect()
    };
    let (model, run) = (verdicts("model"), verdicts("run"));

    let names: Vec<&String> = model.keys().chain(run.keys().filter(|name| !model.contains_key(*name))).collect();
    let differing: Vec<&str> = names.into_iter().filter(|name| model.get(*name) != run.get(*name)).map(String::as_str).collect();
    assert_eq!(differing, differences, "model {model:?}\nrun {run:?}");
}

fn errors(class: &str, settings: Value) -> (Option<Error>, Option<Error>) {
    (checked(class, &settings, "model").err(), checked(class, &settings, "run").err())
}

fn paths(class: &str, settings: Value) -> (usize, usize) {
    let options = options(settings);
    let model = specification(class, &options).graph().paths().len();
    let run = explore(&Project::open(&project()).unwrap(), class, &options, PATHS).unwrap().paths;

    (model, run)
}

fn transfer(settings: Value, rules: Value) -> Value {
    let mut settings = settings;
    settings["arguments"] = json!(["A", "B", "ref", 10]);
    settings["rules"] = rules;

    settings
}

fn tuples(rules: Value) -> Value {
    json!({ "arguments": { "last": [2, 2], "more": [1, 2] }, "rules": rules })
}

fn withdraws_once() -> Value {
    json!({ "condition": { "status": "failed" }, "then": { "equals": [{ "executed": "withdraw" }, { "value": 1 }] } })
}

fn lossy_transfer(rules: Value) -> Value {
    json!({ "arguments": ["A", "B", "ref", 10], "failures": { "deposit": ["closed"] }, "lostAttempts": 1, "rules": rules })
}

fn standard(settings: Value) -> Value {
    let mut settings = settings;
    settings["standard"] = json!(true);

    settings
}

#[test]
fn exit_of_the_process_is_an_error_of_the_run_engine() {
    let error = |code: u8| checked("App\\Unsupported\\ExitWorkflow", &json!({ "arguments": [code], "standard": true }), "run").err().unwrap().to_string();
    let stopped = "The worker process stops without an error, for example because the workflow code calls exit or die. Throw an ApplicationFailure to fail the workflow, or return to finish it.";

    assert_eq!([error(0), error(1)], [stopped, stopped]);
}

#[test]
fn money_transfer_paths() {
    let settings =
        json!({ "arguments": ["A", "B", "ref", 10], "failures": { "withdraw": ["no money"], "deposit": ["closed"] }, "cancellable": true, "batchSize": 2 });

    assert_eq!(paths(TRANSFER, settings), (10, 10));
}

#[test]
fn trip_booking_paths() {
    let settings = json!({ "arguments": ["Anna"], "failures": { "bookHotel": ["full"], "bookFlight": ["full"], "cancelCar": ["busy"] } });

    assert_eq!(paths("App\\TripBookingWorkflow", settings), (7, 7));
}

#[test]
fn signal_paths() {
    let settings = json!({ "signals": { "addName": [["Ann"], ["Bob"]], "exit": [[]] }, "maxMessages": 3, "batchSize": 2 });

    assert_eq!(paths("App\\SignalWorkflow", settings), (83, 83));
}

#[test]
fn money_batch_paths() {
    let settings = json!({ "arguments": ["bank", 2], "signals": { "withdraw": [["A", "ref-1", 10], ["B", "ref-2", 5]] }, "maxMessages": 2 });

    assert_eq!(paths("App\\MoneyBatchWorkflow", settings), (12, 12));
}

#[test]
fn cancellation_scope_paths() {
    let settings = json!({ "arguments": ["World"], "failures": { "composeGreeting": ["down"] } });

    assert_eq!(paths("App\\CancellationScopeWorkflow", settings), (72, 72));
}

#[test]
fn update_paths() {
    let settings = json!({ "updates": { "add": [[2], [0]] }, "maxMessages": 1, "results": { "price": [3, 5] }, "failures": { "price": ["unknown"] } });

    assert_eq!(paths("App\\UpdateWorkflow", settings), (19, 19));
}

#[test]
fn subscription_paths() {
    assert_eq!(paths("App\\SubscriptionWorkflow", json!({ "arguments": ["user"], "cancellable": true, "maxOperations": 9 })), (10, 10));
}

#[test]
fn retry_limit_paths() {
    assert_eq!(paths("App\\Semantics\\RetryLimitWorkflow", json!({ "lostAttempts": 2 })), (4, 4));
}

#[test]
fn cluster_paths() {
    let settings = json!({
        "signals": { "start": [[]], "shutdown": [[]] },
        "updates": { "assign": [["job-1", 2]] },
        "maxMessages": 2,
        "batchSize": 2,
        "results": { "find_bad_nodes": [[]] },
        "maxOperations": 2
    });

    assert_eq!(paths("App\\ClusterWorkflow", settings), (45, 45));
}

#[test]
fn child_workflow_paths() {
    let settings = json!({ "arguments": ["Ann"], "results": { "Child": ["done"] }, "failures": { "Child": ["down"] }, "cancellable": true });

    assert_eq!(paths("App\\ParentWorkflow", settings), (23, 23));
}

#[test]
fn no_lost_attempt_after_the_end() {
    let settings = json!({ "lostAttempts": 1, "rules": { "LostAtTheEnd": { "reachable": { "greater": [{ "executed": "withdraw" }, { "value": 0 }] } } } });

    compare("App\\Semantics\\OpenActivityWorkflow", settings, &[]);
}

#[test]
fn bounded_goals() {
    let rules = json!({ "Completes": { "eventually": { "status": "completed" } } });
    for bound in [1, 2] {
        compare(TRANSFER, transfer(json!({ "maxOperations": bound }), rules.clone()), &[]);
    }
    compare(TRANSFER, transfer(json!({ "maxOperations": 3, "failures": { "deposit": ["closed"] } }), rules.clone()), &[]);
    compare("App\\MoneyBatchWorkflow", json!({ "arguments": ["B", 0], "maxOperations": 1, "rules": rules }), &[]);
}

#[test]
fn endless_workflow_goal() {
    let settings =
        json!({ "arguments": ["user"], "maxOperations": 9, "rules": { "Charges": { "eventually": { "completed": "Subscription.chargeMonthlyFee" } } } });

    compare("App\\SubscriptionWorkflow", settings, &[]);
}

#[test]
fn tuple_rules() {
    let rules = json!({
        "Completes": { "reachable": { "status": "completed" } },
        "Continues": { "reachable": { "status": "continued" } },
        "NeverContinues": { "never": { "status": "continued" } }
    });

    compare(TUPLES, tuples(rules), &[]);
}

#[test]
fn closed_run_after_the_bound() {
    let settings =
        json!({ "arguments": { "good": [false], "bad": [true] }, "maxOperations": 1, "rules": { "Completes": { "eventually": { "status": "completed" } } } });

    compare("App\\Semantics\\LeaveEarlyWorkflow", settings, &[]);
}

#[test]
fn bounded_conditions() {
    let deposits = json!({ "Deposits": { "leadsTo": { "from": { "started": "deposit" }, "to": { "completed": "deposit" } } } });
    let failed = json!({ "FailedDeposit": { "leadsTo": { "from": { "failed": "deposit" }, "to": { "status": "failed" } } } });

    compare(TRANSFER, transfer(json!({ "maxOperations": 1 }), deposits), &[]);
    compare(TRANSFER, transfer(json!({ "maxOperations": 3 }), failed), &[]);
}

#[test]
fn transfer_rules() {
    let rules = json!({
        "Ends": { "eventually": "finished" },
        "NeverFails": { "never": { "status": "failed" } },
        "FailedDeposit": { "when": { "condition": { "failed": "deposit" }, "then": { "status": "failed" } } },
        "FailedStays": { "step": { "from": { "status": "failed" }, "to": { "not": { "status": "completed" } } } },
        "RunningDoesNotFail": { "step": { "from": { "status": "running" }, "to": { "not": { "status": "failed" } } } },
        "Starts": { "step": { "from": { "status": "new" }, "to": { "status": "running" } } },
        "OneWithdrawal": { "when": { "condition": { "completed": "deposit" }, "then": { "equals": [{ "calls": "withdraw" }, { "value": 1 }] } } },
        "DepositsTheSum": { "when": { "condition": { "started": "deposit" }, "then": { "calledWith": { "name": "deposit", "arguments": ["B", "ref", 10] } } } },
        "DepositAfterWithdrawal": { "when": { "condition": { "open": "deposit" }, "then": { "completed": "withdraw" } } }
    });

    compare(TRANSFER, transfer(json!({}), rules.clone()), &[]);
    compare(TRANSFER, transfer(json!({ "failures": { "deposit": ["closed"] } }), rules), &[]);
}

fn charge_after_a_cancellation(class: &str) -> Value {
    let no_charge = json!({ "not": { "started": "charge" } });
    let rule = json!({ "step": { "from": { "and": ["cancelRequested", no_charge.clone()] }, "to": no_charge } });
    let results = json!({ "Offer": ["accepted"], "charge": [null] });
    let settings = json!({ "results": results, "cancellable": true, "rules": { "NoCharge": rule } });
    let [model, run] = ["model", "run"].map(|engine| {
        let outcomes = checked(class, &settings, engine).unwrap();
        assert_eq!(outcomes.len(), 2);
        json!([outcomes[0].verdict, outcomes[0].values, outcomes[1].verdict])
    });
    assert_eq!(model, run);

    model
}

#[test]
fn success_of_an_operation_after_a_cancellation_request() {
    let values = json!(["cancellation request = true", "started(charge) = true"]);

    assert_eq!(charge_after_a_cancellation("App\\Scopes\\ChargedAfterCancelWorkflow"), json!(["violated", values, "holds"]));
    assert_eq!(charge_after_a_cancellation("App\\Scopes\\ReleasedAfterCancelWorkflow"), json!(["holds", [], "holds"]));
}

#[test]
fn operation_that_never_succeeds() {
    let rules = json!({ "Fails": { "eventually": { "status": "failed" } }, "Completes": { "reachable": { "status": "completed" } } });

    compare(TRANSFER, transfer(json!({ "results": { "deposit": [] }, "failures": { "deposit": ["closed"] } }), rules), &[]);
}

#[test]
fn received_messages() {
    let test = json!({ "and": [{ "status": "completed" }, { "equals": [{ "received": "addName" }, { "value": 2 }] }, { "equals": [{ "received": "exit" }, { "value": 1 }] }] });
    let settings = json!({ "signals": { "addName": [["Ann"]], "exit": [[]] }, "maxMessages": 3, "rules": { "TwoNames": { "reachable": test } } });

    compare("App\\SignalWorkflow", settings, &[]);
}

#[test]
fn retry_limits() {
    let first_call_lost =
        json!({ "and": [{ "equals": [{ "calls": "withdraw" }, { "value": 1 }] }, { "greater": [{ "executed": "withdraw" }, { "value": 0 }] }] });
    let rules = json!({ "Once": { "never": first_call_lost }, "Twice": { "reachable": { "greater": [{ "executed": "withdraw" }, { "value": 2 }] } } });

    compare("App\\Semantics\\RetryLimitWorkflow", json!({ "lostAttempts": 1, "rules": rules }), &[]);
}

#[test]
fn case_rules() {
    let rules = json!({
        "InWorld": { "when": withdraws_once() },
        "InCase": { "given": { "lostAttempts": 0 }, "when": withdraws_once() },
        "Lossy": { "given": { "failures": { "deposit": ["closed"] } }, "when": withdraws_once() },
        "FailedDeposit": { "given": { "failures": { "deposit": [] } }, "when": { "condition": { "failed": "deposit" }, "then": { "status": "failed" } } },
        "DepositFails": { "given": { "results": { "deposit": [] } }, "eventually": { "status": "failed" } }
    });

    compare(TRANSFER, lossy_transfer(rules), &[]);
}

#[test]
fn case_tuples() {
    let rules = json!({
        "Continues": { "given": { "arguments": ["last"] }, "reachable": { "status": "continued" } },
        "NeverProcesses": { "given": { "arguments": ["more"] }, "never": { "started": "process" } }
    });

    compare(TUPLES, tuples(rules), &[]);
}

#[test]
fn standard_checks_of_the_transfer() {
    compare(TRANSFER, standard(json!({ "arguments": ["A", "B", "ref", 10], "failures": { "deposit": ["closed"] } })), &[]);
}

#[test]
fn run_engine_knows_the_operations_of_the_converter() {
    compare("App\\TripBookingWorkflow", standard(json!({ "arguments": ["Anna"] })), &["StandardCompensationsAllStart"]);
}

#[test]
fn standard_checks_of_the_semantics_fixtures() {
    compare("App\\Semantics\\OpenActivityWorkflow", standard(json!({})), &[]);
    compare("App\\Semantics\\PhpErrorWorkflow", standard(json!({})), &[]);
    compare("App\\Semantics\\RunningHandlerWorkflow", standard(json!({ "signals": { "start": [[]] } })), &["StandardAwaitsAreYielded"]);
    compare("App\\Semantics\\RunningHandlerWorkflow", standard(json!({})), &["StandardAwaitsAreYielded"]);
}

#[test]
fn case_of_the_standard_checks() {
    let settings = json!({
        "arguments": ["A", "B", "ref", 10],
        "failures": { "withdraw": ["no funds"], "deposit": ["closed"] },
        "standard": { "given": { "results": { "withdraw": [] } } }
    });

    compare(TRANSFER, settings, &[]);
}

#[test]
fn message_that_does_not_come() {
    let settings = json!({ "signals": { "exit": [[]] }, "rules": { "Ends": { "eventually": "finished" } } });

    compare("App\\SignalWorkflow", settings, &[]);
}

const NO_RESULT: &str = "The operation deposit has no result and no failure. Give the option \"results\": {\"deposit\": [<result>]} or \"failures\": {\"deposit\": [\"<message>\"]}.";

#[test]
fn same_errors() {
    let unknown_status = transfer(json!({}), json!({ "Done": { "eventually": { "status": "done" } } }));
    let unknown_property = transfer(json!({}), json!({ "Balance": { "always": { "equals": [{ "property": ["balance"] }, { "value": 0 }] } } }));
    let unknown_message = transfer(json!({}), json!({ "Stops": { "reachable": { "equals": [{ "received": "stop" }, { "value": 1 }] } } }));
    let no_result = transfer(json!({ "results": { "deposit": [] } }), json!({ "Ends": { "eventually": "finished" } }));
    let added_failure = lossy_transfer(json!({ "Ends": { "given": { "failures": { "deposit": ["busy"] } }, "eventually": "finished" } }));
    let no_batch = transfer(json!({}), json!({ "Ends": { "given": { "batchSize": 0 }, "eventually": "finished" } }));
    let unknown_update = transfer(json!({}), json!({ "Stops": { "reachable": { "equals": [{ "acceptedUpdates": "stop" }, { "value": 1 }] } } }));

    let project = |reason: &str| Some(Error::Project(reason.into()));
    assert_eq!(
        [unknown_status, unknown_property, unknown_message, no_result, added_failure, no_batch, unknown_update].map(|settings| errors(TRANSFER, settings)),
        [
            (project("The status done does not exist."), project("The status done does not exist.")),
            (
                project("The workflow has no property balance in the rule Balance. Change or remove balance."),
                project("The workflow has no property balance in the rule Balance. Change or remove balance.")
            ),
            (
                project("The workflow has no signal or update stop in the rule Stops. Change or remove stop."),
                project("The workflow has no signal or update stop in the rule Stops. Change or remove stop.")
            ),
            (project(NO_RESULT), project(NO_RESULT)),
            (project("The case of the rule Ends adds the failure busy of deposit."), project("The case of the rule Ends adds the failure busy of deposit.")),
            (project("The option batchSize must be 1 or more."), project("The option batchSize must be 1 or more.")),
            (
                project("The workflow has no update stop in the rule Stops. Change or remove stop."),
                project("The workflow has no update stop in the rule Stops. Change or remove stop.")
            ),
        ]
    );
}

#[test]
fn undeclared_property_of_a_property() {
    let rules = json!({ "Colour": { "never": { "equals": [{ "property": ["basket", "colour"] }, { "value": 1 }] } } });

    let project = |reason: &str| Some(Error::Project(reason.into()));
    assert_eq!(
        errors("App\\Run\\ShapesWorkflow", json!({ "rules": rules })),
        (
            project("The workflow has no property colour in the rule Colour. Change or remove colour. Available names: items, owner."),
            project("The workflow has no property colour in the rule Colour. Change or remove colour. Available names: items, owner.")
        )
    );
}

fn run_verdicts(class: &str, settings: Value) -> Vec<(String, Verdict, Option<String>)> {
    checked(class, &settings, "run").unwrap().into_iter().map(|outcome| (outcome.check, outcome.verdict, outcome.message)).collect()
}

fn finishes(class: &str, settings: Value) -> Vec<(String, Verdict, Option<String>)> {
    run_verdicts(class, standard(settings)).into_iter().filter(|(check, ..)| check == "StandardFinishes").collect()
}

#[test]
fn cancellation_that_does_not_come() {
    assert_eq!(
        finishes("App\\SignalWorkflow", json!({ "cancellable": true })),
        [(
            "StandardFinishes".into(),
            Verdict::Violated,
            Some("A run of the workflow does not finish when each signal and update of the world arrives.".into())
        )]
    );
    compare("App\\SignalWorkflow", standard(json!({ "cancellable": true })), &["StandardAwaitsAreYielded"]);
}

#[test]
fn run_that_fails_after_the_message_bound() {
    assert_eq!(
        finishes("App\\Run\\LateErrorWorkflow", json!({ "signals": { "go": [[]] } })),
        [(
            "StandardFinishes".into(),
            Verdict::Violated,
            Some("A run of the workflow does not finish when each signal and update of the world arrives.".into())
        )]
    );
    compare("App\\Run\\LateErrorWorkflow", standard(json!({ "signals": { "go": [[]] } })), &["StandardAwaitsAreYielded"]);
}

#[test]
fn result_and_property_paths() {
    let equals = |side: Value, value: Value| json!({ "reachable": { "equals": [side, { "value": value }] } });
    let rules = json!({
        "KeyPath": equals(json!({ "result": ["owner"] }), json!("Ann")),
        "IndexPath": equals(json!({ "result": ["items", "1"] }), json!("pear")),
        "NestedPath": equals(json!({ "result": ["totals", "sum"] }), json!(3)),
        "ObjectPath": equals(json!({ "result": ["basket", "owner"] }), json!("Ann")),
        "PropertyPath": equals(json!({ "property": ["basket", "items", "0"] }), json!("apple"))
    });

    assert_eq!(
        run_verdicts("App\\Run\\ShapesWorkflow", json!({ "rules": rules })),
        ["KeyPath", "IndexPath", "NestedPath", "ObjectPath", "PropertyPath"].map(|name| (name.to_string(), Verdict::Holds, None))
    );
    compare(SHAPES, json!({ "rules": rules }), &[]);
}

#[test]
fn comparison_on_a_missing_path() {
    let rules = json!({
        "MissingResult": { "never": { "equals": [{ "result": ["absent"] }, { "value": null }] } },
        "MissingIndex": { "never": { "equals": [{ "result": ["items", "2"] }, { "value": null }] } },
        "MissingProperty": { "never": { "equals": [{ "property": ["basket", "items", "5"] }, { "value": null }] } },
        "IntoNumber": { "never": { "equals": [{ "result": ["totals", "sum", "0"] }, { "value": null }] } }
    });

    assert_eq!(
        run_verdicts("App\\Run\\ShapesWorkflow", json!({ "rules": rules })),
        ["MissingResult", "MissingIndex", "MissingProperty", "IntoNumber"].map(|name| (name.to_string(), Verdict::Holds, None))
    );
    compare("App\\Run\\ShapesWorkflow", json!({ "rules": rules }), &[]);
}

#[test]
fn child_workflow_counts_one_time() {
    let settings = json!({ "arguments": ["Ann"], "results": { "Child": ["done"] }, "maxOperations": 2, "rules": { "Completes": { "reachable": { "status": "completed" } } } });

    assert_eq!(run_verdicts("App\\ParentWorkflow", settings), [("Completes".to_string(), Verdict::Holds, None)]);
}

#[test]
fn empty_argument_tuples() {
    let settings = json!({ "arguments": {}, "rules": { "Ends": { "eventually": "finished" } } });
    let error = Some(Error::Project("The arguments have no tuple.".into()));

    assert_eq!(errors(TUPLES, settings), (error.clone(), error));
}

#[test]
fn large_integer_comparisons() {
    let small = 9_007_199_254_740_992_i64;
    let large = small + 1;
    let settings = json!({
        "arguments": [large, large],
        "rules": {
            "Distinct": { "never": { "equals": [{ "result": [] }, { "value": small }] } },
            "Less": { "reachable": { "less": [{ "value": small }, { "result": [] }] } },
            "Greater": { "reachable": { "greater": [{ "result": [] }, { "value": small }] } }
        }
    });

    assert_eq!(run_verdicts(TUPLES, settings), ["Distinct", "Less", "Greater"].map(|name| (name.to_string(), Verdict::Holds, None)));
}

#[test]
fn result_paths_keep_key_order() {
    let settings = json!({ "results": { "pay": [{"x": 1, "y": 2}, {"y": 2, "x": 1}, {"x": 1, "y": 2}] } });

    assert_eq!(paths(KEY_ORDER, settings), (2, 2));
}

#[test]
fn result_equality_keeps_key_order() {
    let settings = json!({
        "results": { "pay": [{"x": 1, "y": 2}] },
        "rules": { "Reversed": { "never": { "equals": [{ "result": [] }, { "value": {"y": 2, "x": 1} }] } } }
    });

    compare(KEY_ORDER, settings, &[]);
}

#[test]
fn called_with_keeps_key_order() {
    let settings = json!({
        "results": { "pay": [[]] },
        "rules": { "Reversed": { "never": { "calledWith": { "name": "pay", "arguments": [{"y": 2, "x": 1}] } } } }
    });

    compare(KEY_ORDER, settings, &[]);
}

#[test]
fn standard_check_name_in_use() {
    let rules = json!({ "StandardFinishes": { "eventually": "finished" } });
    let error = Some(Error::Project(
        "The rule name StandardFinishes is already in use, because the standard check StandardFinishes defines it. Give the rule another name.".into(),
    ));

    assert_eq!(errors(TRANSFER, standard(transfer(json!({}), rules))), (error.clone(), error));
}

#[test]
fn standard_case_name_in_use() {
    let rules = json!({ "StandardFinishes": { "eventually": "finished" } });
    let settings = transfer(json!({ "standard": { "given": {} } }), rules);
    let error = Some(Error::Project(
        "The rule name StandardFinishes is already in use, because the standard check StandardFinishes defines it. Give the rule another name.".into(),
    ));

    assert_eq!(errors(TRANSFER, settings), (error.clone(), error));
}

fn supports_property_hooks() -> bool {
    std::process::Command::new("php").args(["-n", "-r", "exit(PHP_VERSION_ID < 80400 ? 1 : 0);"]).status().unwrap().success()
}

#[test]
fn observation_skips_property_hooks() {
    if !supports_property_hooks() {
        return;
    }
    let settings = json!({ "rules": { "NoReads": { "eventually": { "equals": [{ "result": [] }, { "value": 0 }] } } } });

    compare("App\\Run\\WatchWorkflow", settings, &[]);
}

#[test]
fn deep_property_value() {
    let path = ["first", "next", "next", "next", "next", "next", "value"];
    let settings = json!({ "rules": { "Deep": { "reachable": { "equals": [{ "property": path }, { "value": 7 }] } } } });

    assert_eq!(run_verdicts("App\\Run\\GraphWorkflow", settings), [("Deep".into(), Verdict::Holds, None)]);
}

#[test]
fn cycle_marks_only_the_current_path() {
    let path = ["alias", "next", "next", "next", "next", "next", "next"];
    let settings = json!({ "rules": { "Cycle": { "reachable": { "equals": [{ "property": path }, { "value": { "$ref": "App\\Run\\Link" } }] } } } });

    assert_eq!(run_verdicts("App\\Run\\GraphWorkflow", settings), [("Cycle".into(), Verdict::Holds, None)]);
}

#[test]
fn virtual_property_has_no_stored_value() {
    if !supports_property_hooks() {
        return;
    }
    let settings = json!({ "rules": { "Virtual": { "reachable": { "equals": [{ "property": ["virtual"] }, { "value": 1 }] } } } });

    assert_eq!(
        checked("App\\Run\\WatchWorkflow", &settings, "run").err(),
        Some(Error::Project("The workflow has no property virtual in the rule Virtual. Change or remove virtual. Available names: reads, watched.".into()))
    );
}

fn result_reachable(class: &str, settings: Value, path: &[&str], value: Value, expected: Verdict) {
    let message = (expected == Verdict::Violated).then_some("The state of the rule ValueFound is not reachable.");
    result_verdict(class, settings, path, value, expected, message);
}

fn result_unreachable_without_signal(class: &str, settings: Value, path: &[&str], value: Value, signal: &str) {
    let message = format!(
        "The state of the rule ValueFound is not reachable. The world permits no signal {signal}. Give the option \"signals\": {{\"{signal}\": [[...]]}} with one list of arguments for each delivery, for example [[]] for one delivery with no arguments."
    );
    result_verdict(class, settings, path, value, Verdict::Violated, Some(&message));
}

fn result_verdict(class: &str, mut settings: Value, path: &[&str], value: Value, expected: Verdict, message: Option<&str>) {
    settings["rules"] = json!({ "ValueFound": { "reachable": { "equals": [{ "result": path }, { "value": value }] } } });
    for engine in ["model", "run"] {
        let outcomes = checked(class, &settings, engine).unwrap();
        assert_eq!(crate::rules::verdicts(&outcomes), [("ValueFound", expected, message.is_none(), message)], "{engine}");
    }
}

#[test]
fn continuation_has_no_result() {
    result_unreachable_without_signal("App\\Run\\AgainWorkflow", json!({}), &[], json!("M"), "go");
}

#[test]
fn continuation_has_no_result_path() {
    result_unreachable_without_signal("App\\Run\\AgainWorkflow", json!({}), &["0"], json!("M"), "go");
}

#[test]
fn failure_has_no_result() {
    let settings = transfer(json!({ "results": { "deposit": [] }, "failures": { "deposit": ["closed"] } }), json!({}));
    result_reachable(TRANSFER, settings, &[], json!("paid"), Verdict::Violated);
}

#[test]
fn only_a_completed_run_has_a_null_result() {
    result_unreachable_without_signal("App\\Run\\AgainWorkflow", json!({}), &[], Value::Null, "go");
}

#[test]
fn await_number_resolves_after_registration() {
    result_reachable("App\\Run\\AwaitNumberWorkflow", json!({}), &[], json!(true), Verdict::Holds);
}

#[test]
fn activity_failure_message() {
    let settings = json!({ "arguments": [false], "results": { "a": [] }, "failures": { "a": [{ "class": "ApplicationFailure", "message": "bad", "type": "", "nonRetryable": false }] } });
    result_reachable("App\\Run\\ActivityMessageWorkflow", settings, &[], json!(": bad"), Verdict::Holds);
}

#[test]
fn stored_activity_failure_message() {
    let settings = json!({ "arguments": [true], "results": { "a": [] }, "failures": { "a": [{ "class": "ApplicationFailure", "message": "bad", "type": "", "nonRetryable": false }] } });
    result_reachable("App\\Run\\ActivityMessageWorkflow", settings, &[], json!(": bad"), Verdict::Holds);
}

#[test]
fn continuation_arguments_are_not_results() {
    for when in ["now", "timer", "signal"] {
        let settings = json!({ "arguments": [when], "signals": { "go": [[when == "signal"]] }, "maxMessages": 2, "batchSize": 2 });
        let argument = if when == "now" { "M" } else { "S" };
        result_reachable("App\\Run\\AgainWorkflow", settings, &[], json!([argument]), Verdict::Violated);
    }
}

#[test]
fn cancelled_cleanup_has_no_result() {
    for step in ["timer", "activity", "wait"] {
        let settings = json!({ "arguments": [step], "cancellable": true, "batchSize": 2 });
        result_unreachable_without_signal("App\\Run\\FailedRunWorkflow", settings, &[], json!("C"), "fail");
    }
}

#[test]
fn failed_returned_activity_has_no_result() {
    let settings = json!({ "arguments": ["return"], "results": { "a": [] }, "failures": { "a": ["bad"] } });
    result_unreachable_without_signal("App\\Run\\FailedRunWorkflow", settings, &[], json!("X"), "fail");
}

#[test]
fn signal_failure_does_not_block_a_result_check() {
    for application in [true, false] {
        let settings = json!({ "arguments": ["timer"], "signals": { "fail": [[application]] }, "maxMessages": 2, "batchSize": 2 });
        result_reachable("App\\Run\\FailedRunWorkflow", settings, &[], json!("D"), Verdict::Holds);
    }
}

fn check_scope(class: &str, mut settings: Value, expected: &str, excluded: &str) {
    settings["rules"] = json!({
        "Expected": { "reachable": { "equals": [{ "result": [] }, { "value": expected }] } },
        "Excluded": { "never": { "equals": [{ "result": [] }, { "value": excluded }] } }
    });

    assert_eq!(run_verdicts(class, settings.clone()), ["Expected", "Excluded"].map(|name| (name.to_string(), Verdict::Holds, None)));
    compare(class, settings, &[]);
}

#[test]
fn cancelled_scope_refuses_the_next_request() {
    check_scope("App\\Run\\CancelledRequestWorkflow", json!({}), "C", "D");
}

#[test]
fn timer_resume_changes_the_owner_of_the_queued_request() {
    let class = "App\\Run\\QueuedRequestWorkflow";
    check_scope(class, json!({ "arguments": [true] }), "D", "C");
    check_scope(class, json!({ "arguments": [false] }), "C", "D");
}

#[test]
fn detached_scope_keeps_the_request_on_client_cancellation() {
    check_scope("App\\Run\\DetachedRequestWorkflow", json!({ "cancellable": true }), "D", "C");
}

const SHAPES: &str = "App\\Run\\ShapesWorkflow";

#[test]
fn list_indexes_require_canonical_digits() {
    for (key, item) in [("01", "pear"), ("+1", "pear"), ("00", "apple"), ("-0", "apple")] {
        result_reachable(SHAPES, json!({}), &["items", key], json!(item), Verdict::Violated);
    }
}

fn shape_rule(rule: Value, verdict: Verdict, message: Option<&str>) {
    let settings = json!({ "rules": { "CheckShape": rule } });
    for engine in ["model", "run"] {
        let outcomes = checked(SHAPES, &settings, engine).unwrap();
        assert_eq!(crate::rules::verdicts(&outcomes), [("CheckShape", verdict, verdict == Verdict::Holds, message)], "{engine}");
    }
}

#[test]
fn null_object_property_exists() {
    shape_rule(json!({ "reachable": { "equals": [{ "property": ["basket"] }, { "value": null }] } }), Verdict::Holds, None);
}

#[test]
fn integer_result_does_not_equal_text() {
    result_reachable(SHAPES, json!({}), &["totals", "sum"], json!("3"), Verdict::Violated);
}

#[test]
fn called_with_checks_argument_types() {
    let rules = json!({ "NoText": { "never": { "calledWith": { "name": "withdraw", "arguments": ["A", "ref", "10"] } } } });
    let settings = transfer(json!({}), rules);
    for engine in ["model", "run"] {
        let outcomes = checked(TRANSFER, &settings, engine).unwrap();
        assert_eq!(crate::rules::verdicts(&outcomes), [("NoText", Verdict::Holds, true, None)]);
    }
}

#[test]
fn empty_and_is_true() {
    shape_rule(json!({ "never": { "and": [] } }), Verdict::Violated, Some("The rule CheckShape is violated."));
}

#[test]
fn empty_or_is_false() {
    shape_rule(json!({ "always": { "or": [] } }), Verdict::Violated, Some("The rule CheckShape is violated."));
}

#[test]
fn model_names_are_reserved() {
    for name in ["BatchSize", "Status", "Result"] {
        let error = Some(Error::Project(format!("The rule name {name} is already in use, because the model defines it. Give the rule another name.")));
        assert_eq!(errors(SHAPES, json!({ "rules": { (name): { "eventually": "finished" } } })), (error.clone(), error));
    }
}

#[test]
fn generated_check_names_are_reserved() {
    let rules = json!({ "Overlap": { "when": { "condition": "finished", "then": "finished" } }, "OverlapApplies": { "reachable": "finished" } });
    let error = Some(Error::Project("The rule name OverlapApplies is already in use, because the rule Overlap defines it. Give the rule another name.".into()));
    assert_eq!(errors(SHAPES, json!({ "rules": rules })), (error.clone(), error));
}

#[test]
fn scalar_has_no_nested_key() {
    result_reachable(SHAPES, json!({}), &["totals", "sum", "0"], Value::Null, Verdict::Violated);
}

#[test]
fn text_has_no_numeric_order() {
    shape_rule(json!({ "never": { "less": [{ "result": ["owner"] }, { "value": "B" }] } }), Verdict::Holds, None);
}

#[test]
fn constant_integer_does_not_equal_text() {
    shape_rule(json!({ "always": { "equals": [{ "value": 10 }, { "value": "10" }] } }), Verdict::Violated, Some("The rule CheckShape is violated."));
}

#[test]
fn replay_keeps_the_side_effect_value() {
    let directory = twa::temp_directory("counter").unwrap();
    let file = directory.join("counter");
    std::fs::write(&file, "0").unwrap();
    let settings = json!({
        "arguments": [file], "results": { "number": [1, 2] },
        "rules": {
            "Equal": { "eventually": { "equals": [{ "result": [] }, { "value": true }] } },
            "Different": { "reachable": { "equals": [{ "result": [] }, { "value": false }] } }
        }
    });
    let verdicts = run_verdicts("App\\Run\\CounterWorkflow", settings);
    let count = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_dir_all(directory).unwrap();

    assert_eq!(
        (count.as_str(), verdicts),
        ("1", vec![("Equal".into(), Verdict::Violated, Some("The rule Equal is violated.".into())), ("Different".into(), Verdict::Holds, None),])
    );
}

#[test]
fn object_is_not_a_number() {
    result_reachable(SHAPES, json!({}), &["basket"], json!(2), Verdict::Violated);
}

#[test]
fn object_property_equals_its_fields() {
    let basket = json!({"owner": "Ann", "items": ["apple", "pear"]});
    shape_rule(json!({ "reachable": { "equals": [{ "property": ["basket"] }, { "value": basket }] } }), Verdict::Holds, None);
}

#[test]
fn result_contains_object_fields() {
    let result = json!({"owner": "Ann", "items": ["apple", "pear"], "totals": {"sum": 3}, "basket": {"owner": "Ann", "items": ["apple", "pear"]}});
    result_reachable(SHAPES, json!({}), &[], result, Verdict::Holds);
}

#[test]
fn unknown_object_key_names_the_rule() {
    let settings = json!({
        "arguments": ["basket"],
        "rules": { "Basket": { "reachable": { "equals": [{ "result": ["basket"] }, { "value": 2 }] } } }
    });
    let error = checked("App\\Run\\DynamicObjectWorkflow", &settings, "model").err();
    assert_eq!(error, Some(Error::Project("The rule Basket compares an object that the model cannot show.".into())));
}

#[test]
fn new_run_uses_maximum_version() {
    let settings = json!({
        "results": {"alpha": [1], "beta": [1]},
        "rules": {
            "Old": {"never": {"equals": [{"executed": "alpha"}, {"value": 1}]}},
            "New": {"reachable": {"equals": [{"executed": "beta"}, {"value": 1}]}}
        }
    });
    for engine in ["model", "run"] {
        let outcomes = checked("App\\Run\\VersionWorkflow", &settings, engine).unwrap();
        assert_eq!(crate::rules::verdicts(&outcomes), [("Old", Verdict::Holds, true, None), ("New", Verdict::Holds, true, None)], "{engine}");
    }
}

#[test]
fn repeated_change_keeps_version() {
    result_reachable("App\\Run\\KeptVersionWorkflow", json!({}), &[], json!(1), Verdict::Holds);
}

#[test]
fn variable_change_id() {
    compare("App\\Run\\VariableVersionWorkflow", json!({"standard": true, "results": {"id": ["first", "second"]}}), &[]);
}

#[test]
fn standard_checks_without_arguments() {
    compare("App\\Run\\DefaultArgumentsWorkflow", json!({"standard":true}), &[]);
}

#[test]
fn parameter_defaults_take_priority() {
    result_reachable("App\\Run\\DefaultArgumentsWorkflow", json!({}), &[], json!(["name", 3, null]), Verdict::Holds);
}

#[test]
fn typed_arguments_without_values() {
    result_reachable("App\\Run\\TypedArgumentsWorkflow", json!({}), &[], json!([1, true, [], null, true]), Verdict::Holds);
}

#[test]
fn object_argument_without_values() {
    result_reachable("App\\Dto\\DtoInitWorkflow", json!({}), &[], json!("account1"), Verdict::Holds);
}

#[test]
fn untyped_argument_without_a_value_is_unknown() {
    let outcomes = checked("App\\Run\\UntypedArgumentWorkflow", &json!({ "standard": true }), "model").unwrap();

    assert_eq!(outcomes[0].assumptions, [no_argument("x", "App\\Run\\UntypedArgumentWorkflow::f()", "UntypedArgumentWorkflow.php:14")]);
}

#[test]
fn integer_enum_defaults() {
    result_reachable("App\\Run\\LevelWorkflow", json!({}), &[], json!([true, true]), Verdict::Holds);
}

#[test]
fn empty_arguments_are_explicit() {
    let settings = [json!({"standard":true}), json!({"arguments":[], "standard":true})];
    assert_eq!(
        settings.map(|options| checked("App\\Run\\DefaultArgumentsWorkflow", &options, "model").unwrap().remove(0).assumptions),
        [vec![], vec![no_argument("name", "App\\Run\\DefaultArgumentsWorkflow::f()", "DefaultArgumentsWorkflow.php:14")]]
    );
}

#[test]
fn integer_overflow() {
    let settings = json!({ "arguments": [1], "rules": { "Float": { "reachable": { "equals": [{ "result": [] }, { "value": false }] } } } });

    assert_eq!(checked("App\\Defects\\OverflowWorkflow", &settings, "model").unwrap_err(), outside_the_range("OverflowWorkflow.php", 16));
    assert_eq!(crate::rules::verdicts(&checked("App\\Defects\\OverflowWorkflow", &settings, "run").unwrap()), [("Float", Verdict::Holds, true, None)]);
}

fn outside_the_range(file: &str, line: u32) -> Error {
    Error::Unsupported {
        reason: "The value of the expression is outside the integer range of the model, from -2147483647 to 2147483647".into(),
        file: file.into(),
        line,
        action: String::new(),
    }
}

fn never_finishes(class: &str, settings: Value, engine: &str) -> Result<Value, Error> {
    let mut settings = settings;
    settings["rules"] = json!({ "NeverFinishes": { "never": "finished" } });

    checked(class, &settings, engine).map(|outcomes| serde_json::to_value(outcomes).unwrap())
}

fn finished(trace: Value) -> Value {
    json!([{
        "rule": "NeverFinishes",
        "check": "NeverFinishes",
        "passed": false,
        "verdict": "violated",
        "message": "The rule NeverFinishes is violated.",
        "values": ["finished = true"],
        "trace": trace
    }])
}

#[test]
fn constant_expression_outside_the_integer_range() {
    let class = "App\\Range\\ConstantRangeWorkflow";
    let trace = json!([{
        "status": "completed",
        "events": [{ "event": "start", "arguments": [1] }],
        "commands": [{ "command": "CompleteWorkflow", "id": 1, "result": 2147483649_i64 }, { "command": "Ack" }]
    }]);

    assert_eq!(never_finishes(class, json!({ "arguments": [1] }), "model"), Err(outside_the_range("ConstantRangeWorkflow.php", 16)));
    assert_eq!(never_finishes(class, json!({ "arguments": [1] }), "run"), Ok(finished(trace)));
}

#[test]
fn signal_value_outside_the_integer_range() {
    let class = "App\\Range\\RangeWorkflow";
    let settings = json!({ "arguments": [2147483647], "signals": { "add": [[1]] } });
    let message = "The check NeverFinishes of the rule NeverFinishes stops with an error: The value of the expression is outside the integer range \
        of the model, from -2147483647 to 2147483647 in RangeWorkflow.php:29.";
    let stopped = json!([{
        "rule": "NeverFinishes",
        "check": "NeverFinishes",
        "passed": false,
        "verdict": "error",
        "message": message,
        "trace": [],
    }]);
    let trace = json!([
        { "status": "running", "events": [{ "event": "start", "arguments": [2147483647] }], "commands": [{ "command": "Ack" }] },
        {
            "status": "completed",
            "events": [{ "event": "signal", "message": { "add": [1] } }],
            "commands": [
                { "command": "Ack" },
                { "at": ["workflows/Range/RangeWorkflow.php:23"], "command": "CompleteWorkflow", "id": 1, "result": 9.903520314283042e27 }
            ]
        }
    ]);

    assert_eq!(never_finishes(class, settings.clone(), "model"), Ok(stopped));
    assert_eq!(never_finishes(class, settings, "run"), Ok(finished(trace)));
}

#[test]
fn update_argument_that_does_not_convert() {
    let settings = json!({
        "updates": { "add": [["text"]] },
        "rules": {
            "Rejected": { "reachable": { "equals": [{ "rejectedUpdates": "add" }, { "value": 1 }] } },
            "Accepted": { "reachable": { "equals": [{ "acceptedUpdates": "add" }, { "value": 1 }] } }
        }
    });
    let outcomes = |class: &str, engine: &str| checked(class, &settings, engine).map(|outcomes| serde_json::to_value(outcomes).unwrap());
    let refused = |file: &str, line: u32| Error::Unsupported {
        reason: "The type int does not accept the type string".into(),
        file: file.into(),
        line,
        action: String::new(),
    };
    let rejected = json!([
        { "rule": "Rejected", "check": "Rejected", "passed": true, "verdict": "holds", "message": null, "trace": [] },
        {
            "rule": "Accepted",
            "check": "Accepted",
            "passed": false,
            "verdict": "violated",
            "message": "The state of the rule Accepted is not reachable.",
            "unreached": { "equals": [{ "acceptedUpdates": "add" }, { "value": 1 }] },
            "trace": []
        }
    ]);

    assert_eq!(outcomes("App\\Run\\TypedUpdateWorkflow", "run"), Ok(rejected.clone()));
    assert_eq!(outcomes("App\\Run\\TypedUpdateWorkflow", "model"), Err(refused("TypedUpdateWorkflow.php", 26)));
    assert_eq!(outcomes("App\\UpdateWorkflow", "run"), Ok(rejected));
    assert_eq!(outcomes("App\\UpdateWorkflow", "model"), Err(refused("UpdateWorkflow.php", 32)));
}

#[test]
fn identity_of_arrays_with_values_of_other_types() {
    result_reachable("App\\Defects\\ListIdentityWorkflow", json!({}), &[], json!([false, true]), Verdict::Holds);
}

#[test]
fn loop_over_a_list_that_is_always_empty() {
    result_reachable("App\\Defects\\EmptyPromisesWorkflow", json!({}), &[], json!(0), Verdict::Holds);
}

#[test]
fn message_of_a_child_workflow_failure() {
    let settings = json!({ "results": { "Child": [] }, "failures": { "Child": [{ "class": "ApplicationFailure", "message": "down", "type": "", "nonRetryable": false }] } });
    result_reachable("App\\Defects\\ChildMessageWorkflow", settings, &[], json!(": down"), Verdict::Holds);
}

#[test]
fn trailing_blanks_of_a_failure_message() {
    let settings = json!({ "arguments": [false], "results": { "a": [] }, "failures": { "a": [{ "class": "ApplicationFailure", "message": "down  ", "type": "", "nonRetryable": false }] } });
    result_reachable("App\\Run\\ActivityMessageWorkflow", settings, &[], json!(": down"), Verdict::Holds);
}

#[test]
fn empty_failure_message() {
    let settings = json!({ "arguments": [false], "results": { "a": [] }, "failures": { "a": [{ "class": "ApplicationFailure", "message": "", "type": "", "nonRetryable": false }] } });
    result_reachable("App\\Run\\ActivityMessageWorkflow", settings, &[], json!(":"), Verdict::Holds);
}

#[test]
fn float_identity_of_an_argument_without_a_value() {
    assert_eq!(errors("App\\Defects\\RateWorkflow", json!({ "standard": true })), (None, None));
}

#[test]
fn false_argument_without_a_value() {
    result_reachable("App\\Defects\\FalseArgumentWorkflow", json!({}), &[], json!(false), Verdict::Holds);
}

#[test]
fn interval_from_a_documented_static_method() {
    result_reachable("App\\Docblock\\IntervalWorkflow", json!({}), &[], json!("done"), Verdict::Holds);
}

fn docblock_project(directory: &std::path::Path) -> Project {
    let tests = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let path = |relative: &str| tests.join(relative).to_string_lossy().into_owned();
    let installed = json!({ "packages": [
        { "install-path": path("php/vendor/temporal/sdk"), "autoload": { "psr-4": { "Temporal\\": "src" } } },
        { "install-path": path("docblock/acme"), "autoload": { "psr-4": { "Acme\\Builder\\": "src" }, "files": ["src/helpers.php"] } }
    ] });
    std::fs::create_dir_all(directory.join("project/vendor/composer")).unwrap();
    std::fs::write(directory.join("project/composer.json"), json!({ "autoload": { "psr-4": { "Shop\\": path("docblock/workflows") } } }).to_string()).unwrap();
    std::fs::write(directory.join("project/vendor/composer/installed.json"), installed.to_string()).unwrap();

    Project::open(&directory.join("project")).unwrap()
}

fn docblock_directory() -> std::path::PathBuf {
    twa::temp_directory("docblock").unwrap()
}

fn docblock_model(class: &str, settings: Value) -> Result<Vec<Outcome>, Error> {
    let directory = docblock_directory();
    let outcomes = twa::check(&docblock_project(&directory), class, &options(settings), &directory.join("check"));
    std::fs::remove_dir_all(&directory).unwrap();

    outcomes
}

#[test]
fn activity_id_of_a_stub_from_a_documented_builder_in_a_compatibility_check() {
    let directory = docblock_directory();
    let outcome =
        twa::compatible(&docblock_project(&directory), "Shop\\BuilderWorkflow", "Shop\\BuilderWorkflow", options(json!({})), &directory.join("check"));
    std::fs::remove_dir_all(&directory).unwrap();
    let error =
        Error::Project("Cannot convert Shop\\BuilderWorkflow. Unsupported activity ID of a stub that a foreign builder makes in BuilderWorkflow.php:19. Write an activity stub from Workflow::newActivityStub() in its place, because the tool reads that construct.".into());

    assert_eq!(outcome.err(), Some(error));
}

#[test]
fn cancellation_type_of_a_documented_builder() {
    let settings = json!({ "rules": { "Refused": { "never": { "status": "completed" } } } });
    let outcomes = docblock_model("Shop\\AbandonBuilderWorkflow", settings).unwrap();

    assert_eq!(crate::rules::verdicts(&outcomes), [("Refused", Verdict::Holds, true, None)]);
}

#[test]
fn child_workflow_stub_from_a_documented_builder() {
    let settings = json!({ "rules": { "Shipped": { "reachable": { "equals": [{ "result": [] }, { "value": "Ship" }] } } } });
    let outcomes = docblock_model("Shop\\ChildBuilderWorkflow", settings).unwrap();

    assert_eq!(crate::rules::verdicts(&outcomes), [("Shipped", Verdict::Holds, true, None)]);
}

#[test]
fn child_workflow_stub_from_a_documented_helper() {
    let settings = json!({ "rules": { "Shipped": { "reachable": { "equals": [{ "result": [] }, { "value": "Ship" }] } } } });
    let outcomes = docblock_model("Shop\\ChildHelperWorkflow", settings).unwrap();

    assert_eq!(crate::rules::verdicts(&outcomes), [("Shipped", Verdict::Holds, true, None)]);
}

#[test]
fn activity_stub_from_a_builder_with_a_conditional_return_type() {
    let settings = json!({ "rules": { "Paid": { "reachable": { "equals": [{ "result": [] }, { "value": "pay" }] } } } });
    let outcomes = docblock_model("Shop\\FactoryWorkflow", settings).unwrap();

    assert_eq!(crate::rules::verdicts(&outcomes), [("Paid", Verdict::Holds, true, None)]);
}

#[test]
fn cancellation_type_as_an_argument_of_a_documented_builder() {
    let settings = json!({ "rules": { "Refused": { "never": { "status": "completed" } } } });
    let outcomes = docblock_model("Shop\\AbandonFactoryWorkflow", settings).unwrap();

    assert_eq!(crate::rules::verdicts(&outcomes), [("Refused", Verdict::Holds, true, None)]);
}

#[test]
fn activity_stub_from_a_documented_builder() {
    let settings = json!({ "rules": { "Paid": { "reachable": { "equals": [{ "result": [] }, { "value": "pay" }] } } } });
    let outcomes = docblock_model("Shop\\BuilderWorkflow", settings).unwrap();

    assert_eq!(crate::rules::verdicts(&outcomes), [("Paid", Verdict::Holds, true, None)]);
}

#[test]
fn activity_stub_from_a_documented_builder_after_a_helper() {
    let settings = json!({ "rules": { "Paid": { "reachable": { "equals": [{ "result": [] }, { "value": "pay" }] } } } });
    let outcomes = docblock_model("Shop\\HelperPlainBuilderWorkflow", settings).unwrap();

    assert_eq!(crate::rules::verdicts(&outcomes), [("Paid", Verdict::Holds, true, None)]);
}

#[test]
fn cancellation_type_of_a_documented_builder_after_a_helper() {
    let settings = json!({ "rules": { "Refused": { "never": { "status": "completed" } } } });
    let outcomes = docblock_model("Shop\\HelperAbandonBuilderWorkflow", settings).unwrap();

    assert_eq!(crate::rules::verdicts(&outcomes), [("Refused", Verdict::Holds, true, None)]);
}

#[test]
fn time_value_of_the_workflow() {
    result_reachable("App\\Docblock\\LocalTimeWorkflow", json!({}), &[], json!("done"), Verdict::Holds);
}

#[test]
fn call_of_an_invokable_object() {
    result_reachable("App\\Docblock\\InvokableWorkflow", json!({}), &[], json!(3), Verdict::Holds);
}

#[test]
fn documented_builder_with_a_class_from_a_parameter() {
    let settings = json!({ "rules": { "Paid": { "reachable": { "equals": [{ "result": [] }, { "value": "pay" }] } } } });
    let outcomes = docblock_model("Shop\\HelperWorkflow", settings).unwrap();

    assert_eq!(crate::rules::verdicts(&outcomes), [("Paid", Verdict::Holds, true, None)]);
}

#[test]
fn deferred_start_follows_the_first_signal_and_update() {
    for (enabled, verdict) in [(false, Verdict::Violated), (true, Verdict::Holds)] {
        let settings = json!({
            "flags": {"workflowDeferredHandlerStart": enabled},
            "signals": {"signal": [[]]}, "updates": {"update": [[]]}, "maxMessages": 2, "batchSize": 3
        });
        result_reachable("App\\Run\\HandlerOrderWorkflow", settings, &[], json!("SUM"), verdict);
    }
}

#[test]
fn new_scope_inherits_cancellation() {
    for enabled in [false, true] {
        let settings = json!({"flags": {"propagateCancellationToNewScopes": enabled}, "cancellable": true});
        result_reachable("App\\Run\\NestedCancellationWorkflow", settings, &[], json!(enabled), Verdict::Holds);
    }
}

#[test]
fn unknown_worker_flag() {
    let error = serde_json::from_value::<twa::ModelOptions>(json!({"flags": {"other": true}})).unwrap_err();
    assert_eq!(
        error.to_string(),
        r#"The option "flags" must map workflowDeferredHandlerStart or propagateCancellationToNewScopes to true or false. Example: {"flags": {"workflowDeferredHandlerStart": true}}."#
    );
}

fn plain_yield(mode: &str, mut settings: Value, expected: &str, excluded: &str) {
    settings["arguments"] = json!([mode]);
    settings["results"] = json!({"Child": ["ok"]});
    check_scope("App\\Run\\PlainYieldWorkflow", settings, expected, excluded);
}

#[test]
fn plain_yield_keeps_the_cancelled_scope() {
    for mode in ["value", "bare", "failed", "child"] {
        plain_yield(mode, json!({}), "C", "D");
    }
}

#[test]
fn plain_yield_keeps_the_owner_of_pending_requests() {
    for mode in ["timer", "timeout", "await"] {
        plain_yield(mode, json!({}), "C", "D");
    }
}

#[test]
fn plain_yield_keeps_the_detached_scope() {
    plain_yield("detached", json!({"cancellable": true}), "D", "C");
    plain_yield("nested", json!({}), "D", "C");
}

#[test]
fn plain_yield_keeps_the_scope_in_a_handler() {
    plain_yield("handler", json!({"signals": {"signal": [[]]}, "batchSize": 2}), "C", "D");
    plain_yield("handler", json!({"updates": {"update": [[]]}, "batchSize": 2}), "C", "D");
}

#[test]
fn await_accepts_true_from_a_mixed_callback() {
    result_reachable("App\\Run\\AwaitValueWorkflow", json!({"arguments": [false]}), &[], json!(true), Verdict::Holds);
}

#[test]
fn await_checks_a_number_again_after_registration() {
    result_reachable("App\\Run\\AwaitValueWorkflow", json!({"arguments": [true]}), &[], json!(false), Verdict::Holds);
}

fn any() -> Value {
    json!({ "any": true })
}

fn two_references(rules: Value) -> Value {
    json!({ "arguments": ["bank", 2], "signals": { "withdraw": [["A", "ref-1", 10], ["B", "ref-2", 5]] }, "maxMessages": 2, "rules": rules })
}

fn withdrawals(reference: &str) -> Value {
    json!({ "name": "withdraw", "arguments": [any(), reference, any()] })
}

fn updates(rules: Value) -> Value {
    json!({ "updates": { "add": [[2], [0]] }, "maxMessages": 1, "results": { "price": [3, 5] }, "failures": { "price": ["unknown"] }, "rules": rules })
}

#[test]
fn operation_arguments() {
    let price = |arguments: Value| json!({ "name": "price", "arguments": arguments });
    let more_than_one = |reference: &str| json!({ "greater": [{ "calls": withdrawals(reference) }, { "value": 1 }] });
    let price_rules = json!({
        "OnePriceOneOutcome": { "never": { "and": [{ "completed": price(json!([0])) }, { "failed": price(json!([0])) }] } },
        "SecondPriceStarts": { "reachable": { "and": [{ "started": price(json!([1])) }, { "open": price(json!([1])) }] } },
        "SecondPriceExecutes": { "reachable": { "equals": [{ "executed": price(json!([1])) }, { "value": 1 }] } },
        "NoCancelledPrice": { "never": { "cancelled": price(json!([any()])) } }
    });
    let batch_rules = json!({
        "OneWithdrawalForEachReference": { "never": { "or": [more_than_one("ref-1"), more_than_one("ref-2")] } },
        "DepositGetsTheBalance": {
            "when": { "condition": { "started": "deposit" }, "then": { "calledWith": { "name": "deposit", "arguments": ["bank", any(), 15] } } }
        }
    });

    let one_signal = json!({
        "arguments": ["bank", 1],
        "signals": { "withdraw": [["A", "ref-1", 10]] },
        "rules": { "DepositGetsTheBalance": { "when": { "condition": { "started": "deposit" }, "then": { "calledWith": { "name": "deposit", "arguments": ["bank", any(), 10] } } } } }
    });

    compare("App\\UpdateWorkflow", updates(price_rules), &[]);
    compare("App\\MoneyBatchWorkflow", two_references(batch_rules), &[]);
    compare("App\\MoneyBatchWorkflow", one_signal, &[]);
}

#[test]
fn signal_arguments() {
    let one_signal_of_the_first_reference =
        json!({ "and": [{ "equals": [{ "received": withdrawals("ref-1") }, { "value": 1 }] }, { "equals": [{ "received": "withdraw" }, { "value": 1 }] }] });
    let rules = json!({
        "OnlyTheSignalledReference": { "never": { "and": [one_signal_of_the_first_reference, { "started": withdrawals("ref-2") }] } },
        "TwoSignalsOneWithdrawal": {
            "never": { "and": [{ "equals": [{ "received": withdrawals("ref-1") }, { "value": 2 }] }, { "greater": [{ "calls": "withdraw" }, { "value": 1 }] }] }
        }
    });

    compare("App\\MoneyBatchWorkflow", two_references(rules), &[]);
}

#[test]
fn update_outcomes() {
    let addition = |amount: i64| json!({ "name": "add", "arguments": [amount] });
    let rules = json!({
        "ZeroIsNeverAccepted": { "always": { "equals": [{ "acceptedUpdates": addition(0) }, { "value": 0 }] } },
        "NeverRejected": { "never": { "equals": [{ "rejectedUpdates": addition(0) }, { "value": 1 }] } },
        "NeverCompletes": { "never": { "greater": [{ "completedUpdates": "add" }, { "value": 0 }] } },
        "UpdateFails": { "reachable": { "equals": [{ "failedUpdates": addition(2) }, { "value": 1 }] } },
        "Sixteen": { "reachable": { "equals": [{ "updateResults": { "name": "add", "arguments": [2], "result": 16 } }, { "value": 1 }] } },
        "NeverTwenty": { "never": { "greater": [{ "updateResults": { "name": "add", "result": 20 } }, { "value": 0 }] } },
        "NeverAccepted": { "never": { "greater": [{ "acceptedUpdates": addition(2) }, { "value": 0 }] } },
        "NeverFails": { "never": { "greater": [{ "failedUpdates": "add" }, { "value": 0 }] } }
    });

    compare("App\\UpdateWorkflow", updates(rules), &[]);
}

#[test]
fn one_of_values() {
    let total = |values: &[i64]| {
        let mut items = vec![json!({ "result": [] })];
        items.extend(values.iter().map(|value| json!({ "value": value })));
        json!({ "when": { "condition": { "status": "completed" }, "then": { "oneOf": items } } })
    };
    let rules = json!({ "KnownTotal": total(&[12, 16, 20]), "SmallTotal": total(&[12, 16]) });

    compare("App\\UpdateWorkflow", updates(rules), &[]);
}

#[test]
fn unknown_value_stops_only_the_model() {
    let unknown = "App\\Run\\UnknownValueWorkflow";
    let reference = json!({ "property": ["reference"] });
    let never = json!({ "rules": { "Reference": { "never": { "equals": [reference, { "value": 2000 }] } } } });
    let always = json!({ "rules": { "Reference": { "always": { "equals": [reference, { "value": 0 }] } } } });
    let model_verdicts = |settings: &Value| -> Vec<(String, Verdict, Option<String>)> {
        checked(unknown, settings, "model").unwrap().into_iter().map(|outcome| (outcome.check, outcome.verdict, outcome.message)).collect()
    };
    let error = vec![("Reference".to_string(), Verdict::Error, Some("The rule Reference compares a value that the model does not know: {\"property\":[\"reference\"]}. The value comes from `$this->reference = yield Workflow::sideEffect(static fn(): int => \\random_int(1, 1000));` in UnknownValueWorkflow.php:19.".to_string()))];

    assert_eq!(
        (model_verdicts(&never), run_verdicts(unknown, never), model_verdicts(&always), run_verdicts(unknown, always)),
        (
            error.clone(),
            vec![("Reference".to_string(), Verdict::Holds, None)],
            error,
            vec![("Reference".to_string(), Verdict::Violated, Some("The rule Reference is violated.".to_string()))]
        )
    );
}

fn signal_panic(wait: &str) {
    let settings = json!({
        "arguments": [wait], "signals": {"go": [[]]}, "batchSize": 2, "cancellable": true,
        "results": {"job": [3]},
        "rules": {
            "Observe": {"never": {"and": ["finished", {"equals": [{"received": "go"}, {"value": 1}]}]}},
            "PanicCancel": {"never": {"and": [{"status": "cancelled"}, {"equals": [{"received": "go"}, {"value": 1}]}]}}
        }
    });
    for engine in ["model", "run"] {
        let outcomes = checked("App\\Run\\SignalPanicWorkflow", &settings, engine).unwrap();
        assert_eq!(
            crate::rules::verdicts(&outcomes),
            [
                ("Observe", Verdict::Violated, false, Some("The rule Observe is violated.")),
                ("PanicCancel", Verdict::Violated, false, Some("The rule PanicCancel is violated.")),
            ],
            "{engine}"
        );
    }
}

#[test]
fn cancellation_removes_signal_panic_during_timer() {
    signal_panic("timer");
}

#[test]
fn cancellation_removes_signal_panic_during_activity() {
    signal_panic("activity");
}

#[test]
fn cancellation_removes_signal_panic_during_await() {
    signal_panic("await");
}

fn constructor_before_handler(mut settings: Value) {
    settings["flags"] = json!({"workflowDeferredHandlerStart": true});
    settings["batchSize"] = json!(2);
    settings["rules"] = json!({"R3": {"reachable": {"equals": [{"result": []}, {"value": 3}]}}});
    for engine in ["model", "run"] {
        let outcomes = checked("App\\Run\\ConstructorOrderWorkflow", &settings, engine).unwrap();
        assert_eq!(crate::rules::verdicts(&outcomes), [("R3", Verdict::Holds, true, None)], "{engine}");
    }
}

#[test]
fn constructor_runs_before_the_first_signal() {
    constructor_before_handler(json!({"signals": {"signal": [[]]}}));
}

#[test]
fn constructor_runs_before_the_first_update() {
    constructor_before_handler(json!({"updates": {"update": [[]]}}));
}

const ANY_FAILURE: &str = "App\\Run\\AnyFailureWorkflow";

fn rejected_activities(mode: &str) -> Value {
    json!({"arguments": [mode], "results": {"a": [], "b": []}, "failures": {"a": ["bad a"], "b": ["bad b"]}})
}

#[test]
fn empty_any_message() {
    let message = "Input array must contain at least 1 item but contains only 0 items.";
    result_reachable(ANY_FAILURE, json!({"arguments": ["empty"]}), &[], json!(message), Verdict::Holds);
}

#[test]
fn rejected_any_message() {
    result_reachable(ANY_FAILURE, rejected_activities("message"), &[], json!(""), Verdict::Holds);
}

#[test]
fn rejected_any_count() {
    result_reachable(ANY_FAILURE, rejected_activities("count"), &[], json!(2), Verdict::Holds);
}

#[test]
fn rejected_promise_keeps_the_exception() {
    result_reachable("App\\Run\\RejectedPromiseWorkflow", json!({}), &[], json!("rejected"), Verdict::Holds);
}

const SOME: &str = "App\\Run\\SomeWorkflow";

#[test]
fn some_keeps_keys_in_completion_order() {
    let settings = json!({"arguments": [2], "results": {"a": [1], "b": [2]}});
    result_reachable(SOME, settings, &[], json!({"b": 2, "a": 1}), Verdict::Holds);
}

#[test]
fn some_stops_at_the_requested_count() {
    result_reachable(SOME, json!({"arguments": [1]}), &[], json!({"b": 1}), Verdict::Holds);
}

#[test]
fn some_rejects_when_success_is_impossible() {
    let settings = json!({"arguments": [2], "results": {"a": []}, "failures": {"a": ["bad"]}});
    result_reachable(SOME, settings, &[], json!(1), Verdict::Holds);
}

#[test]
fn some_requires_enough_inputs() {
    let message = "Input array must contain at least 3 items but contains only 2 items.";
    result_reachable(SOME, json!({"arguments": [3]}), &[], json!(message), Verdict::Holds);
}

#[test]
fn some_with_zero_returns_an_empty_array() {
    result_reachable(SOME, json!({"arguments": [0]}), &[], json!([]), Verdict::Holds);
}

#[test]
fn then_transforms_the_activity_result() {
    result_reachable("App\\Run\\ThenWorkflow", json!({"results": {"a": [2]}}), &[], json!(5), Verdict::Holds);
}

#[test]
fn otherwise_recovers_the_activity_failure() {
    let settings = json!({"results": {"a": []}, "failures": {"a": ["bad"]}});
    result_reachable("App\\Run\\OtherwiseWorkflow", settings, &[], json!(7), Verdict::Holds);
}

#[test]
fn always_preserves_the_activity_result() {
    result_reachable("App\\Run\\AlwaysWorkflow", json!({"results": {"a": [2]}}), &[], json!(2), Verdict::Holds);
}

fn unknown_result(kind: &str) {
    let comparison = json!({"equals": [{"result": ["sample"]}, {"value": 1}]});
    let rule = match kind {
        "always" => json!({"always": {"implies": [{"status": "completed"}, comparison]}}),
        "leadsTo" => json!({"leadsTo": {"from": {"status": "completed"}, "to": comparison}}),
        "when" => json!({"when": {"condition": {"status": "completed"}, "then": comparison}}),
        "step" => json!({"step": {"from": {"status": "new"}, "to": comparison}}),
        _ => json!({(kind): comparison}),
    };
    let settings = json!({"rules": {"R0": rule}});
    let outcomes = checked("App\\Run\\UnknownResultWorkflow", &settings, "model").unwrap();
    let outcome = outcomes.iter().find(|outcome| outcome.check == "R0").unwrap();
    assert_eq!(
        (outcome.verdict, outcome.passed, outcome.message.as_deref()),
        (
            Verdict::Error,
            false,
            Some(
                "The rule R0 compares a value that the model does not know: {\"result\":[\"sample\"]}. The value comes from `return yield Workflow::sideEffect(static fn(): array => ['sample' => \\random_int(1, 1000)]);` in UnknownResultWorkflow.php:17."
            )
        )
    );
}

#[test]
fn unknown_reachable() {
    unknown_result("reachable");
}
#[test]
fn unknown_never() {
    unknown_result("never");
}
#[test]
fn unknown_always() {
    unknown_result("always");
}
#[test]
fn unknown_eventually() {
    unknown_result("eventually");
}
#[test]
fn unknown_leads_to() {
    unknown_result("leadsTo");
}
#[test]
fn unknown_when() {
    unknown_result("when");
}
#[test]
fn unknown_step() {
    unknown_result("step");
}

fn task_time(wait: &str) {
    for comparison in ["equal", "same", "less", "greater", "atMost", "atLeast"] {
        let expected = match comparison {
            "same" => wait == "immediate",
            "less" | "greater" => matches!(wait, "timer" | "activity"),
            _ => matches!(wait, "immediate" | "effect"),
        };
        let settings = json!({"arguments": [wait, comparison], "results": {"job": [1]}});
        result_reachable("App\\Run\\TaskTimeWorkflow", settings, &[], json!(expected), Verdict::Holds);
    }
}

#[test]
fn time_in_one_task() {
    task_time("immediate");
}

#[test]
fn time_after_timer() {
    task_time("timer");
}

#[test]
fn time_after_activity() {
    task_time("activity");
}

#[test]
fn time_during_side_effect() {
    task_time("effect");
}

fn request_time(wait: &str, comparison: &str, expected: bool) {
    let settings = json!({"arguments": [wait, comparison], "results": {"job": [1]}});
    result_reachable("App\\Run\\TaskTimeWorkflow", settings, &[], json!(expected), Verdict::Holds);
}

#[test]
fn time_identity_before_activity_yield() {
    request_time("request", "same", true);
}

#[test]
fn time_identity_after_side_effect_with_pending_activity() {
    request_time("requestEffect", "same", false);
}

#[test]
fn time_value_after_side_effect_with_pending_activity() {
    request_time("requestEffect", "equal", true);
}

#[test]
fn result_of_a_timer() {
    let settings = json!({ "rules": { "Empty": { "reachable": { "equals": [{ "result": [] }, { "value": [] }] } } } });

    assert_eq!(run_verdicts("App\\Run\\TimerResultWorkflow", settings.clone()), [("Empty".to_string(), Verdict::Holds, None)]);
    compare("App\\Run\\TimerResultWorkflow", settings, &[]);
}

#[test]
fn default_results_of_each_call() {
    let settings = json!({ "rules": { "Both": { "reachable": { "equals": [{ "result": [] }, { "value": [1, "pay"] }] } } } });

    assert_eq!(run_verdicts("App\\Run\\MixedResultsWorkflow", settings), [("Both".to_string(), Verdict::Holds, None)]);
}

#[test]
fn model_refuses_default_results_of_different_types() {
    let error =
        Error::Project("The calls of pay ask different result types. Set the results of pay. Give the option \"results\": {\"pay\": [<result>]}.".into());

    assert_eq!(checked("App\\Run\\MixedResultsWorkflow", &json!({}), "model").err(), Some(error));
}

#[test]
fn default_results_of_literal_types() {
    let reachable = |value: Value| json!({ "reachable": { "equals": [{ "result": [] }, { "value": value }] } });
    let settings = json!({ "rules": { "Flags": reachable(json!([true, false])), "Opposite": reachable(json!([false, true])) } });

    assert_eq!(
        run_verdicts("App\\Run\\LiteralResultWorkflow", settings.clone()),
        [
            ("Flags".to_string(), Verdict::Holds, None),
            ("Opposite".to_string(), Verdict::Violated, Some("The state of the rule Opposite is not reachable.".into()))
        ]
    );
    compare("App\\Run\\LiteralResultWorkflow", settings, &[]);
    assert_eq!(paths("App\\Run\\LiteralResultWorkflow", json!({})), (1, 1));
}

#[test]
fn cancelled_scope_refuses_a_version_request() {
    let settings = json!({
        "rules": {
            "Cancelled": {"reachable": {"equals": [{"result": []}, {"value": "C"}]}},
            "Done": {"never": {"equals": [{"result": []}, {"value": "D"}]}}
        }
    });

    assert_eq!(
        run_verdicts("App\\Run\\CancelledVersionWorkflow", settings.clone()),
        [("Cancelled".to_string(), Verdict::Holds, None), ("Done".to_string(), Verdict::Holds, None)]
    );
    compare("App\\Run\\CancelledVersionWorkflow", settings, &[]);
}

#[test]
fn float_default_argument() {
    result_reachable("App\\Run\\DefaultFloatWorkflow", json!({}), &[], json!(2), Verdict::Holds);
}

#[test]
fn timer_of_zero_seconds_ends_in_the_same_task() {
    let settings = |seconds: i64| json!({ "arguments": [seconds], "signals": { "poke": [[]] }, "rules": { "Signalled": { "reachable": { "equals": [{ "result": [] }, { "value": [true, true] }] } } } });

    assert_eq!(
        [0, 1].map(|seconds| run_verdicts("App\\Run\\ZeroTimerWorkflow", settings(seconds))),
        [
            vec![("Signalled".to_string(), Verdict::Violated, Some("The state of the rule Signalled is not reachable.".to_string()))],
            vec![("Signalled".to_string(), Verdict::Holds, None)]
        ]
    );
    compare("App\\Run\\ZeroTimerWorkflow", settings(0), &[]);
    compare("App\\Run\\ZeroTimerWorkflow", settings(1), &[]);
}

#[test]
fn command_ids_after_a_version() {
    let settings = json!({ "results": { "beta": [1] }, "rules": { "NeverEnds": { "never": "finished" } } });
    let ids = |engine: &str| -> Vec<Value> {
        let outcomes = checked("App\\Run\\VersionWorkflow", &settings, engine).unwrap();
        let commands = outcomes[0].trace.iter().flat_map(|step| step.commands.as_array().cloned().unwrap_or_default());
        commands.filter(|command| command["command"] != "Ack").map(|command| json!([command["command"], command["id"]])).collect()
    };

    assert_eq!(
        [ids("model"), ids("run")],
        [vec![json!(["ExecuteActivity", 2]), json!(["CompleteWorkflow", 3])], vec![json!(["ExecuteActivity", 2]), json!(["CompleteWorkflow", 3])]]
    );
}

#[test]
fn negative_constant_timer() {
    let settings = json!({ "rules": { "NeverFails": { "never": { "status": "failed" } } } });
    let commands = |engine: &str| -> Value {
        let outcomes = checked("App\\Run\\NegativeTimerWorkflow", &settings, engine).unwrap();
        outcomes[0].trace.last().unwrap().commands.clone()
    };
    let expected = json!([
        { "at": ["workflows/Run/NegativeTimerWorkflow.php:17"], "command": "NewTimer", "id": 1, "milliseconds": 0, "seconds": -90061 },
        { "command": "Ack" },
        { "command": "CompleteWorkflow", "failure": { "class": "ApplicationFailure", "message": "negative duration provided -25h1m1s", "previous": null }, "id": 2 }
    ]);

    assert_eq!([commands("model"), commands("run")], [expected.clone(), expected]);
}

fn witnesses(class: &str, settings: &Value) -> Vec<(Verdict, Option<String>, Vec<Value>)> {
    ["model", "run"]
        .map(|engine| {
            let outcome = checked(class, settings, engine).unwrap().remove(0);
            (outcome.verdict, outcome.message, outcome.trace.iter().map(|step| json!([step.events, step.commands])).collect())
        })
        .into()
}

#[test]
fn version_waits_for_a_signal_of_the_same_task() {
    let settings = json!({ "signals": { "go": [[]] }, "results": { "job": [1] }, "batchSize": 2, "rules": { "NoJob": { "never": { "started": "job" } } } });
    let step = json!([
        [{ "event": "start" }, { "event": "signal", "message": { "go": [] } }],
        [
            { "command": "Ack" },
            { "command": "Ack" },
            { "args": [], "at": ["workflows/Run/GateSignalWorkflow.php:29"], "command": "ExecuteActivity", "id": 2, "name": "job", "wait": false }
        ]
    ]);
    let expected = (Verdict::Violated, Some("The rule NoJob is violated.".to_string()), vec![step]);

    assert_eq!(witnesses("App\\Run\\GateSignalWorkflow", &settings), [expected.clone(), expected]);
}

#[test]
fn version_waits_for_an_update_of_the_same_task() {
    let settings = json!({ "updates": { "go": [[]] }, "results": { "job": [1] }, "batchSize": 2, "rules": { "NoJob": { "never": { "started": "job" } } } });
    let step = json!([
        [{ "event": "start" }, { "event": "update", "message": { "go": [] }, "update": "update-1" }],
        [
            { "command": "Ack" },
            { "command": "UpdateValidated", "update": "update-1" },
            { "command": "UpdateCompleted", "result": null, "update": "update-1" },
            { "args": [], "at": ["workflows/Run/GateUpdateWorkflow.php:29"], "command": "ExecuteActivity", "id": 2, "name": "job", "wait": false }
        ]
    ]);
    let expected = (Verdict::Violated, Some("The rule NoJob is violated.".to_string()), vec![step]);

    assert_eq!(witnesses("App\\Run\\GateUpdateWorkflow", &settings), [expected.clone(), expected]);
}

#[test]
fn cancel_before_the_second_version() {
    let settings = json!({ "cancellable": true, "batchSize": 2, "rules": { "Cancel": { "never": { "status": "cancelled" } } } });
    let failure = json!({ "class": "CanceledFailure", "message": "Attempt to send request to cancelled scope", "previous": null });
    let step = json!([
        [{ "event": "start" }, { "event": "cancel" }],
        [{ "command": "Ack" }, { "command": "Ack" }, { "command": "CompleteWorkflow", "failure": failure, "id": 3 }]
    ]);
    let expected = (Verdict::Violated, Some("The rule Cancel is violated.".to_string()), vec![step]);

    assert_eq!(witnesses("App\\Run\\VersionTwiceWorkflow", &settings), [expected.clone(), expected]);
}

#[test]
fn cancel_of_a_queued_await_timer() {
    let settings = json!({ "cancellable": true, "batchSize": 2, "rules": { "Cancel": { "never": { "status": "cancelled" } } } });
    let failure = json!({ "class": "CanceledFailure", "message": "internal cancel", "previous": null });
    let step = json!([
        [{ "event": "start" }, { "event": "cancel" }],
        [{ "command": "Ack" }, { "command": "Ack" }, { "command": "CompleteWorkflow", "failure": failure, "id": 2 }]
    ]);
    let expected = (Verdict::Violated, Some("The rule Cancel is violated.".to_string()), vec![step]);

    assert_eq!(witnesses("App\\Run\\TimeoutCancelWorkflow", &settings), [expected.clone(), expected]);
}

#[test]
fn answer_of_a_positive_timer() {
    let settings = json!({ "rules": { "Ends": { "never": "finished" } } });
    let steps = vec![
        json!([
            [{ "event": "start" }],
            [{ "at": ["workflows/Run/TimerResultWorkflow.php:17"], "command": "NewTimer", "id": 1, "milliseconds": 0, "seconds": 1 }, { "command": "Ack" }]
        ]),
        json!([
            [{ "event": "reply", "id": 1, "ok": true, "value": [] }],
            [{ "at": ["workflows/Run/TimerResultWorkflow.php:17"], "command": "CompleteWorkflow", "id": 2, "result": [] }]
        ]),
    ];
    let expected = (Verdict::Violated, Some("The rule Ends is violated.".to_string()), steps);

    assert_eq!(witnesses("App\\Run\\TimerResultWorkflow", &settings), [expected.clone(), expected]);
}

#[test]
fn order_of_the_first_commands() {
    let versioned = json!({ "results": { "alpha": [1], "beta": [1] }, "rules": { "Starts": { "never": { "started": "beta" } } } });
    let plain = json!({ "results": { "a": [2] }, "rules": { "Starts": { "never": { "started": "a" } } } });
    let violated = |commands: Value| (Verdict::Violated, Some("The rule Starts is violated.".to_string()), vec![json!([[{ "event": "start" }], commands])]);
    let after = violated(json!([
        { "command": "Ack" },
        { "args": [1], "at": ["workflows/Run/VersionWorkflow.php:22"], "command": "ExecuteActivity", "id": 2, "name": "beta", "wait": false }
    ]));
    let before = violated(json!([
        { "args": [], "at": ["workflows/Run/AlwaysWorkflow.php:18"], "command": "ExecuteActivity", "id": 1, "name": "a", "wait": false },
        { "command": "Ack" }
    ]));

    assert_eq!(
        [witnesses("App\\Run\\VersionWorkflow", &versioned), witnesses("App\\Run\\AlwaysWorkflow", &plain)],
        [vec![after.clone(), after], vec![before.clone(), before]]
    );
}

fn bound_message(settings: Value, rule: &str, check: &str, message: &str, unreached: Value) {
    for engine in ["model", "run"] {
        let outcomes = checked(TRANSFER, &settings, engine).unwrap();
        let entry = outcomes.iter().find(|outcome| outcome.check == check).unwrap();
        assert_eq!(
            json!(entry),
            json!({
                "rule": rule, "check": check, "verdict": "undetermined",
                "passed": false, "message": message, "unreached": unreached, "trace": []
            })
        );
    }
}

#[test]
fn bound_message_for_finish() {
    bound_message(
        transfer(json!({"maxOperations": 1, "standard": true}), json!({})),
        "StandardCanFinish",
        "StandardCanFinish",
        "No run of the workflow finishes before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.",
        json!("finished"),
    );
}

#[test]
fn bound_message_for_start() {
    bound_message(
        transfer(json!({"maxOperations": 0, "standard": true}), json!({})),
        "StandardStarts_deposit",
        "StandardStarts_deposit",
        "No run starts deposit before the bound maxOperations = 0 stopped a run. Give a larger maxOperations.",
        json!({"started": "deposit"}),
    );
}

#[test]
fn bound_message_for_reachable() {
    let settings = transfer(json!({"maxOperations": 5}), json!({"End": {"given": {"maxOperations": 1}, "reachable": "finished"}}));
    bound_message(
        settings,
        "End",
        "End",
        "The state of the rule End is not reachable before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.",
        json!("finished"),
    );
}

#[test]
fn bound_message_for_condition() {
    let settings = transfer(json!({"maxOperations": 1}), json!({"Paid": {"when": {"condition": {"completed":"deposit"}, "then":"finished"}}}));
    bound_message(
        settings,
        "Paid",
        "PaidApplies",
        "The condition of the rule Paid never holds before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.",
        json!({"completed": "deposit"}),
    );
}

#[test]
fn bound_message_for_goal() {
    let settings = transfer(json!({"maxOperations": 1}), json!({"Done": {"eventually":"finished"}}));
    bound_message(
        settings,
        "Done",
        "DoneReaches",
        "The rule Done does not get to its goal before the bound maxOperations = 1 stopped a run. Give a larger maxOperations.",
        json!("finished"),
    );
}

#[test]
fn bound_message_for_a_check_without_a_violation() {
    let settings = json!({"maxOperations": 2, "rules": {"NeverDeposits": {"never": {"started": "deposit"}}}});
    for engine in ["model", "run"] {
        let outcomes = checked("App\\Defects\\BoundedLoopWorkflow", &settings, engine).unwrap();
        assert_eq!(
            json!(outcomes),
            json!([{
                "rule": "NeverDeposits", "check": "NeverDeposits", "verdict": "undetermined", "passed": false,
                "message": "The check NeverDeposits found no violation before the bound maxOperations = 2 stopped a run. Give a larger maxOperations.",
                "trace": []
            }])
        );
    }
}

#[test]
fn bound_that_stops_no_run_keeps_holds() {
    let verdict = |bound: usize, engine: &str| {
        let settings = json!({"maxOperations": bound, "rules": {"NeverFails": {"never": {"status": "failed"}}}});
        let outcomes = checked("App\\Defects\\BoundedLoopWorkflow", &settings, engine).unwrap();
        outcomes.into_iter().map(|outcome| (outcome.check, outcome.verdict, outcome.passed, outcome.message)).collect::<Vec<_>>()
    };
    let stopped = "The check NeverFails found no violation before the bound maxOperations = 3 stopped a run. Give a larger maxOperations.";
    for engine in ["model", "run"] {
        assert_eq!(
            [verdict(4, engine), verdict(3, engine)],
            [vec![("NeverFails".into(), Verdict::Holds, true, None)], vec![("NeverFails".into(), Verdict::Undetermined, false, Some(stopped.into()))]]
        );
    }
}

#[test]
fn workflow_that_never_ends_is_undetermined_at_the_bound() {
    let settings = json!({"maxOperations": 3, "standard": true});
    let stopped = |check: &str| {
        (
            check.to_string(),
            Verdict::Undetermined,
            format!(
                "The check {check} found no violation before the bound maxOperations = 3 stopped a run. The run repeats timer in EndlessTimerWorkflow.php:18 and can go on with no end. Give a world that ends the loop with the option signals, updates, failures or cancellable."
            ),
        )
    };
    let expected = vec![
        (
            "StandardCanFinish".to_string(),
            Verdict::Undetermined,
            "No run of the workflow finishes before the bound maxOperations = 3 stopped a run. The run repeats timer in EndlessTimerWorkflow.php:18 and can go on with no end. Give a world that ends the loop with the option signals, updates, failures or cancellable.".to_string(),
        ),
        stopped("StandardFinishes"),
        stopped("StandardNoOpenOperationAtTheEnd"),
        stopped("StandardNoPhpError"),
        stopped("StandardHandlersFinishAtTheEnd"),
    ];
    for engine in ["model", "run"] {
        let outcomes = checked("App\\Defects\\EndlessTimerWorkflow", &settings, engine).unwrap();
        let verdicts: Vec<_> = outcomes.into_iter().map(|outcome| (outcome.check, outcome.verdict, outcome.message.unwrap())).collect();
        assert_eq!(verdicts, expected);
    }
}

#[test]
fn default_argument_in_the_scope_of_the_callee() {
    result_reachable("App\\Defects\\CalleeDefaultWorkflow", json!({}), &[], json!(6), Verdict::Holds);
}

#[test]
fn change_in_a_side_effect_with_a_value_that_the_model_does_not_know() {
    let error = Some(Error::Unsupported {
        reason: "Unsupported change in a side effect with a value that the model does not know".into(),
        file: "EffectCounterWorkflow.php".into(),
        line: 20,
        action: String::new(),
    });
    assert_eq!(checked("App\\Defects\\EffectCounterWorkflow", &json!({}), "model").err(), error);
}

#[test]
fn change_in_a_side_effect_in_the_run_engine() {
    let settings = json!({ "rules": { "ValueFound": { "reachable": { "equals": [{ "result": [] }, { "value": 1 }] } } } });
    let outcomes = checked("App\\Defects\\EffectCounterWorkflow", &settings, "run").unwrap();
    assert_eq!(crate::rules::verdicts(&outcomes), [("ValueFound", Verdict::Holds, true, None)]);
}

#[test]
fn activity_proxy_property_with_a_docblock() {
    let settings = json!({ "rules": { "Paid": { "reachable": { "equals": [{ "result": [] }, { "value": "pay" }] } } } });
    let outcomes = docblock_model("Shop\\ProxyPropertyWorkflow", settings).unwrap();

    assert_eq!(crate::rules::verdicts(&outcomes), [("Paid", Verdict::Holds, true, None)]);
}

#[test]
fn activity_proxy_from_an_own_method_with_a_docblock() {
    let settings = json!({ "rules": { "Paid": { "reachable": { "equals": [{ "result": [] }, { "value": "pay" }] } } } });
    let outcomes = docblock_model("Shop\\ReturnedProxyWorkflow", settings).unwrap();

    assert_eq!(crate::rules::verdicts(&outcomes), [("Paid", Verdict::Holds, true, None)]);
}

#[test]
fn version_of_a_new_run() {
    result_reachable("App\\Semantics\\VersionWorkflow", json!({}), &[], json!(2), Verdict::Holds);
}

#[test]
fn query_results() {
    let count = json!({ "query": "count" });
    let plus = json!({ "query": { "name": "plus", "arguments": [10] } });
    let rules = json!({
        "CountAtTheEnd": { "when": { "condition": { "status": "completed" }, "then": { "equals": [count, { "value": 2 }] } } },
        "BelowTwo": { "always": { "less": [count, { "value": 2 }] } },
        "PlusTwelve": { "reachable": { "equals": [plus, { "value": 12 }] } },
        "PlusThirteen": { "reachable": { "equals": [plus, { "value": 13 }] } }
    });

    compare("App\\Query\\CounterWorkflow", json!({ "signals": { "add": [[]] }, "maxMessages": 2, "rules": rules }), &[]);
}

fn update_result_values(engine: &str) -> Vec<String> {
    let settings = updates(json!({ "Reply": { "never": { "equals": [{ "updateResults": { "name": "add", "result": 16 } }, { "value": 1 }] } } }));

    checked("App\\UpdateWorkflow", &settings, engine).unwrap().remove(0).values
}

#[test]
fn model_update_result_values() {
    assert_eq!(update_result_values("model"), ["updateResults(add, 16) = 1"]);
}

#[test]
fn run_update_result_values() {
    assert_eq!(update_result_values("run"), ["updateResults(add, 16) = 1"]);
}

#[test]
fn continuation_arguments() {
    let page = json!({ "continuation": ["0"] });
    let rules = json!({
        "NextPage": { "when": { "condition": { "status": "continued" }, "then": { "equals": [page, { "value": 2 }] } } },
        "PageThree": { "reachable": { "equals": [page, { "value": 3 }] } },
        "NoSecondPage": { "never": { "equals": [page, { "value": 2 }] } },
        "NoThirdArgument": { "never": { "equals": [{ "continuation": ["2"] }, { "continuation": ["2"] }] } }
    });

    compare("App\\ContinueAsNewWorkflow", json!({ "arguments": { "more": [1, 2], "last": [2, 2] }, "rules": rules }), &[]);
}

#[test]
fn compound_assignment_reads_the_target_after_its_value() {
    let reached = |value: Value| json!({ "reachable": { "equals": [{ "result": [] }, { "value": value }] } });
    let rules = json!({ "FirstWait": reached(json!([8, [10, 23], 6])), "SecondWait": reached(json!([8, [13, 20], 6])) });
    let settings = json!({ "signals": { "add": [[5]] }, "results": { "count": [3] }, "rules": rules });
    for engine in ["model", "run"] {
        let outcomes = checked("App\\Defects\\TallyWorkflow", &settings, engine).unwrap();
        assert_eq!(crate::rules::verdicts(&outcomes), [("FirstWait", Verdict::Holds, true, None), ("SecondWait", Verdict::Holds, true, None)], "{engine}");
    }
}

#[test]
fn variable_operand_is_read_after_the_other_operand() {
    result_reachable("App\\Defects\\OperandOrderWorkflow", json!({}), &[], json!([1, 10, "22", 0]), Verdict::Holds);
}

#[test]
fn reversed_list() {
    result_reachable("App\\Defects\\CountdownWorkflow", json!({ "arguments": [3] }), &[], json!([[3, 2, 1], [3], { "0": 3, "a": 1 }, []]), Verdict::Holds);
}

#[test]
fn text_of_an_integer_conversion() {
    result_reachable("App\\Defects\\ReferenceWorkflow", json!({ "arguments": [null, -7] }), &[], json!(["0", "-7|-7", "0"]), Verdict::Holds);
}

#[test]
fn assignment_evaluates_a_computed_key_before_its_value() {
    result_reachable("App\\Defects\\AssignmentOrderWorkflow", json!({}), &[], json!([[1, 0, 0], [1, 0, 0], [0, 0, 0]]), Verdict::Holds);
}

#[test]
fn typed_property_without_a_value_stops_the_first_read() {
    let settings = json!({ "rules": { "Ends": { "never": { "status": "stuck" } } } });
    let message = "Typed property App\\Defects\\NoteWorkflow::$count must not be accessed before initialization";
    let trace = |seen: Value| {
        let record = json!([
            [{ "event": "start" }],
            [
                { "args": [seen], "at": ["workflows/Defects/NoteWorkflow.php:37"], "command": "ExecuteActivity", "id": 1, "name": "record", "wait": false },
                { "command": "Ack" }
            ]
        ]);
        let panic = json!([
            [{ "event": "reply", "id": 1, "ok": true, "value": null }],
            [{ "command": "Panic", "failure": { "class": "Error", "message": message, "previous": null }, "id": 2 }]
        ]);
        (Verdict::Violated, Some("The rule Ends is violated.".to_string()), vec![record, panic])
    };
    let seen = trace(json!([false, "none", true, "set", 7, { "a": 1 }]));

    assert_eq!(witnesses("App\\Defects\\NoteWorkflow", &settings), [seen.clone(), seen]);
}

#[test]
fn undefined_function_gives_an_unknown_value() {
    let class = "App\\Run\\UndefinedFunctionWorkflow";
    let done = json!({ "rules": { "Done": { "reachable": { "equals": [{ "result": [] }, { "value": "done" }] } } } });
    let label = json!({ "rules": { "Label": { "reachable": { "equals": [{ "property": ["label"] }, { "value": "Paid" }] } } } });
    let verdicts = |settings: &Value, engine: &str| -> Vec<(String, Verdict, Option<String>)> {
        checked(class, settings, engine).unwrap().into_iter().map(|outcome| (outcome.check, outcome.verdict, outcome.message)).collect()
    };

    assert_eq!(
        (verdicts(&done, "model"), verdicts(&done, "run"), verdicts(&label, "model"), verdicts(&label, "run")),
        (
            vec![("Done".to_string(), Verdict::Holds, None)],
            vec![("Done".to_string(), Verdict::Holds, None)],
            vec![("Label".to_string(), Verdict::Error, Some("The rule Label compares a value that the model does not know: {\"property\":[\"label\"]}. The value comes from `$this->label = \\ucfirst('paid');` in UndefinedFunctionWorkflow.php:18.".into()))],
            vec![("Label".to_string(), Verdict::Holds, None)]
        )
    );
}

#[test]
fn variable_argument_of_an_undefined_function() {
    let error = Some(Error::Unsupported {
        reason: "Unsupported variable argument of the built-in function similar_text(), which the model does not know".into(),
        file: "UndefinedFunctionVariableWorkflow.php".into(),
        line: 18,
        action: String::new(),
    });

    assert_eq!(errors("App\\Run\\UndefinedFunctionVariableWorkflow", json!({})).0, error);
}

#[test]
fn function_of_the_vendor_folder_without_a_namespace() {
    let error = Error::Unsupported {
        reason: "Unsupported call of the user function config()".into(),
        file: "ConfigWorkflow.php".into(),
        line: 16,
        action: String::new(),
    };

    assert_eq!(docblock_model("Shop\\ConfigWorkflow", json!({})).err(), Some(error));
}

#[test]
fn built_in_value_class_with_unknown_content() {
    result_reachable("App\\Run\\TimeZoneWorkflow", json!({}), &[], json!("done"), Verdict::Holds);
}

#[test]
fn variable_reused_for_another_object_class() {
    let settings = json!({ "results": { "load": [{ "amount": 5, "lines": [] }], "refund": [{ "amount": 2 }] } });
    result_reachable("App\\Lines\\ReusedReceiptWorkflow", settings, &[], json!(3), Verdict::Holds);
}

#[test]
fn property_of_an_element_of_a_json_list() {
    let class = "App\\Lines\\ReceiptLinesWorkflow";
    let settings = json!({
        "results": { "load": [{ "amount": 5, "lines": [{ "amount": 2 }, { "amount": 3 }] }] },
        "rules": { "Zero": { "reachable": { "equals": [{ "result": [] }, { "value": 0 }] } } }
    });
    let error = Error::Unsupported {
        reason: "Unsupported property of the type array".into(),
        file: "ReceiptLinesWorkflow.php".into(),
        line: 29,
        action: String::new(),
    };

    assert_eq!((errors(class, settings.clone()).0, run_verdicts(class, settings)), (Some(error), vec![("Zero".to_string(), Verdict::Holds, None)]));
}

#[test]
fn foreach_over_a_list_in_a_reused_array() {
    result_reachable("App\\Lines\\ArrayLinesWorkflow", json!({ "results": { "cost": [4] } }), &[], json!(6), Verdict::Holds);
}

fn enum_argument(value: Value, shown: &str) {
    let class = "App\\Run\\EnumArgumentWorkflow";
    let settings = json!({ "arguments": [value], "rules": { "Failed": { "reachable": { "status": "failed" } } } });
    let reason = format!(
        "The JSON converter of the SDK accepts only {{\"name\": <case>}} with a case of App\\Dto\\Priority for the argument $priority. The workflow fails with the JSON value {shown}"
    );
    let action = "Give the option \"arguments\" with {\"name\": \"<case>\"} for $priority.".into();
    let error = Error::Unsupported { reason, file: "EnumArgumentWorkflow.php".into(), line: 15, action };

    assert_eq!((errors(class, settings.clone()).0, run_verdicts(class, settings)), (Some(error), vec![("Failed".to_string(), Verdict::Holds, None)]));
}

#[test]
fn enum_argument_with_a_backing_value() {
    enum_argument(json!("high"), "\"high\"");
}

#[test]
fn enum_argument_with_a_value_object() {
    enum_argument(json!({ "value": "high" }), "{\"value\":\"high\"}");
}

#[test]
fn enum_argument_with_a_case_name() {
    result_reachable("App\\Run\\EnumArgumentWorkflow", json!({ "arguments": [{ "name": "High" }] }), &[], json!("high"), Verdict::Holds);
}

#[test]
fn function_with_an_outside_effect_gives_an_unknown_value() {
    let assumption = "The model did not run file_put_contents() in OutsideEffectWorkflow.php:16.";

    unknown_value("App\\Run\\OutsideEffectWorkflow", json!({}), json!({}), &[assumption]);
}

#[test]
fn named_arguments_of_an_own_method() {
    result_reachable("App\\Run\\NamedArgumentWorkflow", json!({}), &[], json!(9), Verdict::Holds);
}

#[test]
fn instanceof_of_objects_and_values() {
    result_reachable("App\\Run\\InstanceOfWorkflow", json!({}), &[], json!([true, false, false]), Verdict::Holds);
}

#[test]
fn named_argument_that_the_method_does_not_declare() {
    let message = "Unknown named parameter $rebate";
    let failure = json!({ "class": "Error", "message": message, "previous": null });
    let steps = vec![json!([[{ "event": "start" }], [{ "command": "Panic", "failure": failure, "id": 1 }, { "command": "Ack" }]])];

    assert_eq!(
        php_error("App\\Run\\UnknownNamedArgumentWorkflow", &json!({ "standard": true })),
        raised("stuck", &format!("Error: {message} at workflows/Run/UnknownNamedArgumentWorkflow.php:16"), steps)
    );
}

#[test]
fn default_result_of_an_activity_with_an_object_type() {
    let rules = json!({ "One": { "reachable": { "equals": [{ "result": [] }, { "value": 1 }] } } });

    assert_eq!(run_verdicts("App\\Dto\\DtoResultWorkflow", json!({ "rules": rules })), [("One".to_string(), Verdict::Holds, None)]);
    compare("App\\Dto\\DtoResultWorkflow", json!({ "rules": rules }), &[]);
}

#[test]
fn sent_signals() {
    let go = json!({ "sentSignals": { "name": "unblock", "arguments": ["go"] } });
    let rules = json!({
        "SentOnce": { "when": { "condition": "finished", "then": { "equals": [go, { "value": 1 }] } } },
        "NeverSent": { "never": { "greater": [{ "sentSignals": "unblock" }, { "value": 0 }] } },
        "SentWithOtherArgument": { "reachable": { "greater": [{ "sentSignals": { "name": "unblock", "arguments": ["stop"] } }, { "value": 0 }] } },
        "NoOtherSignal": { "always": { "equals": [{ "sentSignals": "other" }, { "value": 0 }] } },
        "ToTheChild": { "reachable": { "equals": [{ "sentSignals": { "name": "unblock", "child": "Child" } }, { "value": 1 }] } },
        "ToAWorkflow": { "reachable": { "equals": [{ "sentSignals": { "name": "unblock", "workflow": "other" } }, { "value": 1 }] } }
    });
    let settings = json!({ "arguments": ["Ann"], "results": { "Child": ["done"] }, "failures": { "Child": ["down"] }, "cancellable": true, "rules": rules });

    compare("App\\ParentWorkflow", settings, &[]);
}

#[test]
fn texts_of_plain_values() {
    result_reachable("App\\Defects\\ImplodeWorkflow", json!({}), &[], json!(["5", "", "1,", "", "1-a"]), Verdict::Holds);
}

#[test]
fn next_key_after_text_keys_gaps_and_pop() {
    let expected = json!([{ "x": 1, "0": 2 }, { "5": "a", "2": "b", "6": "c" }, [0, 1, "c"]]);

    result_reachable("App\\Defects\\NextKeyWorkflow", json!({}), &[], expected, Verdict::Holds);
}

fn next_key_stops_the_model(class: &str, value: Value, reason: &str) {
    let settings = json!({ "rules": { "Order": { "reachable": { "equals": [{ "result": [] }, { "value": value }] } } } });
    let error = format!("The check Order of the rule Order stops with an error: {reason}");

    assert_eq!(crate::rules::verdicts(&checked(class, &settings, "model").unwrap()), [("Order", Verdict::Error, false, Some(error.as_str()))]);
    assert_eq!(crate::rules::verdicts(&checked(class, &settings, "run").unwrap()), [("Order", Verdict::Holds, true, None)]);
}

#[test]
fn next_key_after_a_negative_key() {
    next_key_stops_the_model(
        "App\\Defects\\NegativeKeyWorkflow",
        json!({ "-5": "a", "-4": "b" }),
        "PHP 8.2 and PHP 8.3 give a different next key after a negative array key.",
    );
}

#[test]
fn next_key_after_pop_of_the_largest_key() {
    next_key_stops_the_model(
        "App\\Defects\\PoppedKeyWorkflow",
        json!({ "5": "y" }),
        "The model does not keep the next key of an array after array_pop() removes its largest key.",
    );
}

#[test]
fn match_and_switch_read_a_variable_subject_after_the_condition() {
    result_reachable("App\\Defects\\MatchOrderWorkflow", json!({}), &[], json!(["b", "a", 0, "default"]), Verdict::Holds);
}

#[test]
fn match_that_splits_the_step_keeps_the_values_before_it() {
    result_reachable("App\\Defects\\MatchStepWorkflow", json!({}), &[], json!([[1, 2, 1, 2, 3], "2x", 2]), Verdict::Holds);
}

#[test]
fn call_of_a_closure_reads_its_captures_before_the_arguments() {
    result_reachable("App\\Defects\\CapturedStepWorkflow", json!({}), &[], json!([[2, 1], [2, 1], 2]), Verdict::Holds);
}

#[test]
fn read_of_an_absent_key_gives_null() {
    result_reachable("App\\Defects\\AbsentKeyWorkflow", json!({}), &[], json!(["v", "v", "v", 0, 4, "|0", null, 7]), Verdict::Holds);
}

#[test]
fn sprintf_counts_the_arguments_that_the_model_does_not_know() {
    result_reachable("App\\Defects\\FormatCountWorkflow", json!({}), &[], json!("3 arguments are required, 2 given"), Verdict::Holds);
}

#[test]
fn write_into_an_element_of_a_scalar_after_an_earlier_operand() {
    result_reachable("App\\Defects\\ScalarElementWorkflow", json!({}), &[], json!("Cannot use a scalar value as an array"), Verdict::Holds);
}

#[test]
fn empty_array_and_null_as_operands() {
    result_reachable("App\\Defects\\EmptyOperandWorkflow", json!({}), &[], json!([0, [], null]), Verdict::Holds);
}

#[test]
fn strict_comparison_of_different_types() {
    result_reachable("App\\Defects\\StrictEqualityWorkflow", json!({ "arguments": [null, null] }), &[], json!([true, false, true, true]), Verdict::Holds);
}

#[test]
fn payload_omits_an_uninitialized_property_where_the_data_converter_omits_it() {
    let arguments = json!([[{ "size": 1 }, { "main": { "size": 1 }, "drafts": [] }]]);
    let result = json!({ "main": { "title": null, "size": 1 }, "drafts": [] });
    let rules = json!({
        "Stored": { "reachable": { "calledWith": { "name": "record", "arguments": arguments } } },
        "Sent": { "reachable": { "equals": [{ "result": [] }, { "value": result }] } }
    });
    for engine in ["model", "run"] {
        let outcomes = checked("App\\Defects\\DraftWorkflow", &json!({ "rules": rules }), engine).unwrap();
        assert_eq!(crate::rules::verdicts(&outcomes), [("Stored", Verdict::Holds, true, None), ("Sent", Verdict::Holds, true, None)], "{engine}");
    }
}

#[test]
fn child_with_a_generator_return_type() {
    let reason = "Set the results of GeneratorChild. Give the option \"results\": {\"GeneratorChild\": [<result>]}.";
    let outcomes = checked("App\\Run\\GeneratorParentWorkflow", &json!({ "standard": true }), "model").unwrap();

    assert_eq!(outcomes[0].assumptions, [no_result("GeneratorChild", "GeneratorParentWorkflow.php:18")]);
    assert_eq!(checked("App\\Run\\GeneratorParentWorkflow", &json!({}), "run").unwrap_err(), Error::Project(reason.into()));
}

#[test]
fn typed_child_without_results() {
    compare("App\\Identity\\ChildResultWorkflow", json!({ "standard": true }), &[]);
}

#[test]
fn executed_child_with_a_type_and_without_results() {
    let rules = json!({
        "Accepted": { "reachable": { "equals": [{ "result": [] }, { "value": true }] } },
        "Refused": { "reachable": { "equals": [{ "result": [] }, { "value": false }] } }
    });

    for engine in ["model", "run"] {
        let outcomes = checked("App\\Run\\ExecutedChildWorkflow", &json!({ "rules": rules }), engine).unwrap();
        assert_eq!(crate::rules::verdicts(&outcomes), [("Accepted", Verdict::Holds, true, None), ("Refused", Verdict::Holds, true, None)], "{engine}");
    }
}

#[test]
fn case_with_one_default_result_of_a_child() {
    let rule = json!({ "given": { "results": { "Child": [true] } }, "never": { "equals": [{ "result": [] }, { "value": false }] } });

    for engine in ["model", "run"] {
        let outcomes = checked("App\\Run\\ExecutedChildWorkflow", &json!({ "rules": { "NotRefused": rule } }), engine).unwrap();
        assert_eq!(crate::rules::verdicts(&outcomes), [("NotRefused", Verdict::Holds, true, None)], "{engine}");
    }
}

#[test]
fn typed_child_without_a_default_result() {
    let reason = "Set the results of Child. Give the option \"results\": {\"Child\": [<result>]}.";

    assert_eq!(checked("App\\Run\\DatedChildWorkflow", &json!({}), "run").unwrap_err(), Error::Project(reason.into()));
}

#[test]
fn uninitialized_property_of_a_variable_with_several_classes() {
    let class = "App\\Lines\\ReusedContainerWorkflow";
    let error = run_verdicts(class, standard(json!({}))).into_iter().find(|(check, ..)| check == "StandardNoPhpError");

    compare(class, standard(json!({})), &[]);
    assert_eq!(error, Some(("StandardNoPhpError".to_string(), Verdict::Violated, Some("PHP raises an error in the workflow code.".into()))));
}

#[test]
fn message_of_a_rethrown_error() {
    result_reachable("App\\Run\\RethrowWorkflow", json!({}), &[], json!("e"), Verdict::Holds);
}

#[test]
fn message_of_the_cause_of_an_error() {
    result_reachable("App\\Run\\CauseWorkflow", json!({}), &[], json!("first"), Verdict::Holds);
}

#[test]
fn local_activity_on_both_engines() {
    let rules = json!({
        "Greets": { "reachable": { "equals": [{ "result": [] }, { "value": "greet" }] } },
        "Fails": { "reachable": { "status": "failed" } },
        "NoLostAttempt": { "never": { "greater": [{ "executed": "greet" }, { "value": 1 }] } }
    });
    let settings = json!({ "arguments": ["Ann"], "failures": { "greet": ["down"] }, "lostAttempts": 1, "rules": rules });

    compare("App\\Run\\LocalActivityWorkflow", settings, &[]);
}

#[test]
fn log_under_is_replaying() {
    let rules = json!({ "Done": { "reachable": { "equals": [{ "result": [] }, { "value": "done" }] } } });

    compare("App\\Run\\ReplayLogWorkflow", json!({ "arguments": ["Ann"], "standard": true, "rules": rules }), &[]);
}

#[test]
fn unpacked_known_lists() {
    let rules = json!({
        "Withdraws": { "reachable": { "calledWith": { "name": "withdraw", "arguments": ["A", "ref", 10] } } },
        "Deposits": { "reachable": { "calledWith": { "name": "deposit", "arguments": ["B", "ref", 10] } } }
    });

    compare("App\\Run\\UnpackedListWorkflow", json!({ "arguments": ["A", "B", 10], "standard": true, "rules": rules }), &[]);
}

#[test]
fn unknown_array_unpacked_into_a_built_in_function() {
    let class = "App\\Run\\UnpackedFormatWorkflow";
    let settings = json!({ "arguments": [["a", "b"]], "rules": { "Done": { "reachable": { "equals": [{ "result": [] }, { "value": "done" }] } } } });
    let verdicts = |engine: &str| -> Vec<(String, Verdict, Option<String>)> {
        checked(class, &settings, engine).unwrap().into_iter().map(|outcome| (outcome.check, outcome.verdict, outcome.message)).collect()
    };

    assert_eq!((verdicts("model"), verdicts("run")), (vec![("Done".to_string(), Verdict::Holds, None)], vec![("Done".to_string(), Verdict::Holds, None)]));
}

#[test]
fn docblock_that_is_not_valid_utf8_is_no_annotation() {
    let settings = json!({ "rules": { "Paid": { "reachable": { "equals": [{ "result": [] }, { "value": "pay" }] } } } });
    let refusal = |class: &str| docblock_model(class, settings.clone()).err().map(|error| error.to_string());

    assert_eq!(
        (refusal("Shop\\InvalidDocblockWorkflow"), refusal("Shop\\UndocumentedProxyWorkflow")),
        (
            Some("Unsupported call Factory::untyped(): the method Acme\\Builder\\Factory::untyped() returns the value of ActivityBuilder->build(): the method Acme\\Builder\\ActivityBuilder::build() returns a value that the model does not know in InvalidDocblockWorkflow.php:20.".into()),
            Some("Unsupported call Factory::untyped(): the method Acme\\Builder\\Factory::untyped() returns the value of ActivityBuilder->build(): the method Acme\\Builder\\ActivityBuilder::build() returns a value that the model does not know in UndocumentedProxyWorkflow.php:19.".into())
        )
    );
}

#[test]
fn variadic_parameter_is_a_list() {
    let rules = json!({ "Two": { "reachable": { "equals": [{ "result": [] }, { "value": 2 }] } } });

    assert_eq!(run_verdicts("App\\Run\\VariadicCountWorkflow", json!({ "rules": rules.clone() })), vec![("Two".to_string(), Verdict::Holds, None)]);
    compare("App\\Run\\VariadicCountWorkflow", json!({ "rules": rules }), &[]);
}

#[test]
fn local_activity_and_unpacking_with_unicode_names() {
    let rules = json!({ "Greets": { "reachable": { "equals": [{ "result": [] }, { "value": "greet" }] } } });

    compare("App\\Run\\UnicodeLocalWorkflow", json!({ "arguments": ["Ann"], "standard": true, "rules": rules }), &[]);
}

#[test]
fn function_without_source_is_an_assumption() {
    let rules = json!({ "Done": { "reachable": { "equals": [{ "result": [] }, { "value": "done" }] } } });
    let outcomes = checked("App\\Run\\ConfigFunctionWorkflow", &json!({ "arguments": ["name"], "rules": rules }), "model").unwrap();
    let assumption = |line: u32| format!("The model did not run config() in ConfigFunctionWorkflow.php:{line}.");

    assert_eq!(
        outcomes.into_iter().map(|outcome| (outcome.check, outcome.verdict, assumed(&outcome.assumptions, &outcome.library_calls))).collect::<Vec<_>>(),
        vec![("Done".to_string(), Verdict::Holds, vec![assumption(18), assumption(19)])]
    );
}

#[test]
fn array_literal_reads_a_variable_key_after_its_value() {
    result_reachable("App\\Defects\\LiteralOrderWorkflow", json!({}), &[], json!([{ "1": 0 }, { "1": { "1": 0 } }, { "0": 0, "2": 1 }]), Verdict::Holds);
}

#[test]
fn typed_places_give_the_type_error_of_php() {
    let settings = |mode: i64| json!({ "arguments": [mode], "rules": { "Ends": { "never": { "status": "stuck" } } } });
    let panic = |mode: i64, message: &str| {
        let failure = json!({ "class": "TypeError", "message": message, "previous": null });
        let steps = vec![json!([[{ "event": "start", "arguments": [mode] }], [{ "command": "Panic", "failure": failure, "id": 1 }, { "command": "Ack" }]])];
        let witness = (Verdict::Violated, Some("The rule Ends is violated.".to_string()), steps);
        [witness.clone(), witness]
    };

    assert_eq!(
        [0, 1, 2].map(|mode| witnesses("App\\Defects\\TypedValueWorkflow", &settings(mode))),
        [
            panic(0, "Cannot assign null to property App\\Defects\\TypedValueWorkflow::$total of type int"),
            panic(1, "App\\Defects\\TypedValueWorkflow::size(): Return value must be of type int, string returned"),
            panic(2, "App\\Defects\\TypedValueWorkflow::code(): Return value must be of type int, none returned"),
        ]
    );
}

#[test]
fn unobserved_option_with_an_unknown_float() {
    let coefficient = "The tool does not know the value of the argument $coefficient of Temporal\\Common\\RetryOptions::withBackoffCoefficient() in UnobservedOptionWorkflow.php:33. It assumes that the value fits the type float.";

    check_unknown_option("UnobservedOptionWorkflow", coefficient, &Verdict::Undetermined);
}

#[test]
fn observed_retry_limit_from_an_unknown_value() {
    let limit = "The tool does not know the retry limit of the activity withdraw in ObservedOptionWorkflow.php:26. It checks every count of lost attempts that the option lostAttempts permits.";

    check_unknown_option("ObservedOptionWorkflow", limit, &Verdict::Holds);
}

fn check_unknown_option(name: &str, assumption: &str, error: &Verdict) {
    let outcomes = checked(&format!("App\\Run\\{name}"), &json!({ "standard": true, "lostAttempts": 1 }), "model").unwrap();
    let config = format!("The model did not run config() in {name}.php:33.");
    let expected = |check: &str| if check == "StandardNoPhpError" { error } else { &Verdict::Holds };

    assert_eq!(outcomes.len(), 6);
    for outcome in outcomes {
        assert_eq!(
            (&outcome.verdict, assumed(&outcome.assumptions, &outcome.library_calls)),
            (expected(&outcome.check), vec![assumption.to_string(), config.clone()])
        );
    }
}

#[test]
fn run_engine_stops_at_the_memory_budget() {
    let message = Some("The check stopped at the memory limit of 16 MB. Give the option maxOperations or a smaller world.".to_string());
    let outcomes = checked("App\\Run\\TimersWorkflow", &json!({ "arguments": [2], "standard": true, "memory": 16 }), "run").unwrap();

    assert_eq!(
        outcomes.into_iter().map(|outcome| (outcome.check, outcome.verdict, outcome.message)).collect::<Vec<_>>(),
        [
            ("StandardCanFinish".to_string(), Verdict::Undetermined, message.clone()),
            ("StandardFinishes".to_string(), Verdict::Undetermined, message.clone()),
            ("StandardNoOpenOperationAtTheEnd".to_string(), Verdict::Undetermined, message.clone()),
            ("StandardNoPhpError".to_string(), Verdict::Undetermined, message.clone()),
            ("StandardHandlersFinishAtTheEnd".to_string(), Verdict::Undetermined, message),
        ]
    );
}

#[test]
fn return_type_error_of_a_handler_that_is_not_a_generator() {
    let settings = |set: bool| json!({ "arguments": [set], "rules": { "Ends": { "never": "finished" } } });
    let message = "App\\Defects\\TypedResultWorkflow::run(): Return value must be of type int, null returned";
    let previous = json!({ "class": "TypeError", "message": message, "previous": null });
    let failure = json!({ "class": "InvalidArgumentException", "message": message, "previous": previous });
    let steps =
        vec![json!([[{ "event": "start", "arguments": [false] }], [{ "command": "CompleteWorkflow", "failure": failure, "id": 1 }, { "command": "Ack" }]])];
    let failed = (Verdict::Violated, Some("The rule Ends is violated.".to_string()), steps);

    assert_eq!(witnesses("App\\Defects\\TypedResultWorkflow", &settings(false)), [failed.clone(), failed]);
    result_reachable("App\\Defects\\TypedResultWorkflow", json!({ "arguments": [true] }), &[], json!(3), Verdict::Holds);
}

#[test]
fn trace_shows_arrays_as_json_encode_gives_them() {
    let sent = json!({ "b": 1, "a": [1, 2] });
    let settings = json!({ "signals": { "add": [[sent]] }, "rules": { "Ends": { "never": "finished" } } });
    let values = json!([{ "x": 1, "5": [2, { "y": 3 }], "z": [] }, { "1": "a" }, [sent]]);
    let at = |line: u32| json!([format!("workflows/Defects/KeyFormWorkflow.php:{line}")]);
    let steps = json!([
        [[{ "event": "start" }], [{ "command": "Ack" }]],
        [
            [{ "event": "signal", "message": { "add": [sent] } }],
            [{ "command": "Ack" }, { "args": [values], "at": at(31), "command": "ExecuteActivity", "id": 1, "name": "record", "wait": false }]
        ],
        [[{ "event": "reply", "id": 1, "ok": true, "value": null }], [{ "at": at(33), "command": "CompleteWorkflow", "id": 2, "result": values }]]
    ]);
    let witness = json!(["violated", "The rule Ends is violated.", steps]).to_string();

    assert_eq!(serde_json::to_string(&witnesses("App\\Defects\\KeyFormWorkflow", &settings)).unwrap(), format!("[{witness},{witness}]"));
}

#[test]
fn object_identity_never_equals_a_value() {
    let class = "App\\Defects\\IdentityWorkflow";
    result_reachable(class, json!({ "arguments": [true] }), &[], json!([false, false, false, "other"]), Verdict::Holds);
    result_reachable(class, json!({ "arguments": [false] }), &[], json!([true, false, true, "one"]), Verdict::Holds);
}

#[test]
fn object_that_other_code_writes_to_an_array_property_leaves_the_model() {
    let reached = |exit: i64, rule: Value| json!({ "arguments": [exit], "results": { "record": [null], "Child": [null] }, "updates": { "show": [[]] }, "rules": { "Seen": { "reachable": rule } } });
    let drafts = json!([{ "size": 1 }]);
    let hidden = "The rule Seen compares an object that the model cannot show.";
    let unknown = |value: &str| format!("The rule Seen compares a value that the model does not know: {value}.");
    let cases = [
        (reached(0, json!({ "equals": [{ "result": [] }, { "value": drafts }] })), hidden.into()),
        (reached(1, json!({ "calledWith": { "name": "record", "arguments": [drafts] } })), unknown("the arguments [[{\"size\":1}]] of record")),
        (reached(2, json!({ "calledWith": { "name": "Child", "arguments": [drafts] } })), unknown("the arguments [[{\"size\":1}]] of Child")),
        (reached(3, json!({ "equals": [{ "continuation": ["0"] }, { "value": drafts }] })), hidden.into()),
        (reached(4, json!({ "equals": [{ "query": "drafts" }, { "value": drafts }] })), unknown("{\"query\":\"drafts\"}")),
        (
            reached(4, json!({ "equals": [{ "updateResults": { "name": "show", "result": drafts } }, { "value": 1 }] })),
            unknown("the result [{\"size\":1}] of the update show"),
        ),
        (reached(0, json!({ "equals": [{ "property": ["folder", "drafts"] }, { "value": [{ "title": null, "size": 1 }] }] })), hidden.into()),
    ];
    for (settings, message) in cases {
        let verdicts = |class: &str, engine: &str| {
            crate::rules::verdicts(&checked(class, &settings, engine).unwrap())
                .into_iter()
                .map(|(_, verdict, _, message)| (verdict, message.map(String::from)))
                .collect::<Vec<_>>()
        };
        let holds = vec![(Verdict::Holds, None)];
        let mixed = match checked("App\\Defects\\MixedObjectWorkflow", &settings, "model") {
            Ok(_) => verdicts("App\\Defects\\MixedObjectWorkflow", "model"),
            Err(error) => vec![(Verdict::Error, Some(error.to_string()))],
        };
        assert_eq!(mixed, vec![(Verdict::Error, Some(message))], "{settings}");
        let class = "App\\Defects\\OutsideObjectWorkflow";
        assert_eq!([verdicts(class, "model"), verdicts(class, "run")], [holds.clone(), holds], "{settings}");
    }
}

#[test]
fn interpolated_text_with_an_unknown_value() {
    check_both_answers("App\\Run\\InterpolatedUnknownWorkflow", "$key === 'order-eu'", 19);
}

#[test]
fn declared_return_type_with_an_unknown_value() {
    check_both_answers("App\\Run\\DeclaredUnknownWorkflow", "$this->region() === 'eu'", 16);
}

fn first_commands(class: &str, engine: &str) -> Vec<(String, Option<u64>)> {
    let outcomes = checked(class, &json!({ "rules": { "NeverEnds": { "never": "finished" } } }), engine).unwrap();
    let commands = serde_json::to_value(&outcomes[0].trace[0].commands).unwrap();

    commands.as_array().unwrap().iter().map(|command| (command["command"].as_str().unwrap().to_string(), command["id"].as_u64())).collect()
}

#[test]
fn metadata_commands_on_both_engines() {
    for engine in ["model", "run"] {
        assert_eq!(
            first_commands("App\\Run\\MetadataWorkflow", engine),
            vec![
                ("UpsertWorkflowSearchAttributes".to_string(), Some(1)),
                ("UpsertWorkflowTypedSearchAttributes".to_string(), Some(2)),
                ("UpsertMemo".to_string(), Some(3)),
                ("NewTimer".to_string(), Some(4)),
                ("Ack".to_string(), None)
            ],
            "{engine}"
        );
    }
}

#[test]
fn empty_metadata_sends_no_command() {
    for engine in ["model", "run"] {
        assert_eq!(first_commands("App\\Run\\EmptyMetadataWorkflow", engine), vec![("NewTimer".to_string(), Some(1)), ("Ack".to_string(), None)], "{engine}");
    }
}

#[test]
fn nested_element_that_does_not_exist() {
    result_reachable("App\\Defects\\NestedKeyWorkflow", json!({}), &[], json!([{ "x": { "y": 5 } }, { "x": { "y": 5, "z": [6] } }, 7, false]), Verdict::Holds);
}

#[test]
fn side_effect_gives_an_object_for_an_array_with_keys() {
    let settings = json!({ "rules": { "Effect": { "reachable": { "equals": [{ "result": [] }, { "value": false }] } } } });
    let error = "The check Effect of the rule Effect stops with an error: The SDK gives an object in place of an array with keys from a side effect.";
    let verdicts = |engine: &str| {
        crate::rules::verdicts(&checked("App\\Defects\\EffectValueWorkflow", &settings, engine).unwrap())
            .into_iter()
            .map(|(_, verdict, _, message)| (verdict, message.map(String::from)))
            .collect::<Vec<_>>()
    };

    assert_eq!([verdicts("model"), verdicts("run")], [vec![(Verdict::Error, Some(error.to_string()))], vec![(Verdict::Holds, None)]]);
}

#[test]
fn object_as_a_default_of_a_parameter() {
    result_reachable("App\\Run\\DefaultObjectWorkflow", json!({}), &[], json!(1), Verdict::Holds);
}

#[test]
fn variable_argument_of_a_built_in_function_without_references() {
    let rules = json!({ "Paid": { "reachable": { "equals": [{ "result": [] }, { "value": "Paid" }] } } });
    let outcomes = checked("App\\Run\\UnknownBuiltInWorkflow", &json!({ "rules": rules }), "model").unwrap();

    assert_eq!(
        crate::rules::verdicts(&outcomes),
        [(
            "Paid",
            Verdict::Error,
            false,
            Some(
                "The rule Paid compares a value that the model does not know: {\"result\":[]}. The value comes from `return \\ucfirst($label);` in UnknownBuiltInWorkflow.php:18."
            )
        )]
    );
}

#[test]
fn json_object_without_an_array_type_is_an_object_of_the_class_std_class() {
    let object = json!({ "a": 1 });
    let lists = json!({ "find": [null], "nearest": [null], "Child": [null] });
    let returned = json!({ "Converted": { "reachable": { "equals": [{ "result": [] }, { "value": false }] } } });
    let queried = json!({ "Converted": { "reachable": { "equals": [{ "query": { "name": "shape", "arguments": [object] } }, { "value": false }] } } });
    let result = |mode: u32, name: &str, line: u32| {
        let mut results = lists.clone();
        results[name] = json!([object]);
        let refusal = format!(
            "Unsupported result of {name} that the SDK gives as an object of the class stdClass in DecodedObjectWorkflow.php:{line}. Declare the return type array for {name}, so that the SDK gives an array."
        );
        (json!({ "arguments": [mode, null], "results": results, "rules": returned }), refusal)
    };
    let argument = |settings: Value, name: &str, line: u32| {
        let refusal = format!(
            "Unsupported argument ${name} that the SDK gives as an object of the class stdClass in DecodedObjectWorkflow.php:{line}. Declare the parameter type array, so that the SDK gives an array."
        );
        (settings, refusal)
    };
    let cases = [
        argument(json!({ "arguments": [0, object], "results": lists, "rules": returned }), "given", 43),
        argument(json!({ "arguments": [4, null], "results": lists, "signals": { "put": [[object]] }, "rules": returned }), "value", 23),
        argument(json!({ "arguments": [4, null], "results": lists, "updates": { "change": [[object]] }, "rules": returned }), "value", 29),
        argument(json!({ "arguments": [4, null], "results": lists, "rules": queried }), "value", 37),
        result(1, "find", 49),
        result(2, "nearest", 52),
        result(3, "Child", 55),
    ];
    for (settings, refusal) in cases {
        assert_eq!(
            crate::rules::verdicts(&checked("App\\Defects\\DecodedObjectWorkflow", &settings, "run").unwrap()),
            [("Converted", Verdict::Holds, true, None)],
            "{settings}"
        );
        assert_eq!(checked("App\\Defects\\DecodedObjectWorkflow", &settings, "model").unwrap_err().to_string(), refusal, "{settings}");
    }
}

#[test]
fn promise_scope_and_deferred_never_equal_a_value() {
    result_reachable(
        "App\\Defects\\HandleIdentityWorkflow",
        json!({ "arguments": [0], "results": { "record": [null] } }),
        &[],
        json!([[], false, true]),
        Verdict::Holds,
    );
}

#[test]
fn nullsafe_method_call() {
    result_reachable("App\\Run\\NullsafeWorkflow", json!({}), &[], json!("none-box"), Verdict::Holds);
}

#[test]
fn return_type_of_a_built_in_function() {
    result_reachable("App\\Run\\ClockReturnWorkflow", json!({}), &[], json!("done"), Verdict::Holds);
}

#[test]
fn array_of_unknown_values_fits_the_return_type_array() {
    result_reachable("App\\Run\\OpaqueArrayReturnWorkflow", json!({}), &[], json!("done"), Verdict::Holds);
}

#[test]
fn activity_class_from_a_parameter_of_a_helper() {
    result_reachable("App\\Run\\ClassStringWorkflow", json!({ "results": { "step": [7] } }), &[], json!(7), Verdict::Holds);
}

#[test]
fn run_engine_memory_grows_with_the_path_and_not_with_its_square() {
    if std::env::var_os(OWN_PROCESS).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "engines::run_engine_memory_grows_with_the_path_and_not_with_its_square"])
            .env(OWN_PROCESS, "1")
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
        return;
    }
    let outcomes = checked("App\\Run\\TimersWorkflow", &json!({ "arguments": [1000], "standard": true, "memory": 160 }), "run").unwrap();

    assert_eq!(outcomes.iter().map(|outcome| outcome.verdict).collect::<Vec<_>>(), [Verdict::Holds; 5]);
}

#[test]
fn bound_on_a_run_that_repeats_its_operations_names_the_loop() {
    let outcomes = checked("App\\Defects\\RenewalWorkflow", &json!({ "standard": true, "maxOperations": 6 }), "model").unwrap();
    let refund = outcomes.iter().find(|outcome| outcome.check == "StandardStarts_refund").unwrap();

    assert_eq!(
        (refund.verdict, refund.message.as_deref()),
        (
            Verdict::Undetermined,
            Some(
                "No run starts refund before the bound maxOperations = 6 stopped a run. The run repeats charge in RenewalWorkflow.php:23, timer in RenewalWorkflow.php:22 and can go on with no end. Give a world that ends the loop with the option signals, updates, failures or cancellable."
            )
        )
    );
}

#[test]
fn promise_and_scope_never_leave_the_model() {
    let reached = |exit: i64, rule: Value| json!({ "arguments": [exit], "results": { "record": [null] }, "rules": { "Seen": { "reachable": rule } } });
    let cases = [
        (
            reached(1, json!({ "equals": [{ "result": [] }, { "value": [{}] }] })),
            "The rule Seen compares a value that the model does not know: {\"result\":[]}.",
        ),
        (
            reached(2, json!({ "calledWith": { "name": "record", "arguments": [[{}]] } })),
            "The rule Seen compares a value that the model does not know: the arguments [[{}]] of record.",
        ),
    ];
    for (settings, error) in cases {
        let verdicts = |engine: &str| {
            crate::rules::verdicts(&checked("App\\Defects\\HandleIdentityWorkflow", &settings, engine).unwrap())
                .into_iter()
                .map(|(_, verdict, _, message)| (verdict, message.map(String::from)))
                .collect::<Vec<_>>()
        };
        assert_eq!([verdicts("model"), verdicts("run")], [vec![(Verdict::Error, Some(error.to_string()))], vec![(Verdict::Holds, None)]], "{settings}");
    }
}

#[test]
fn write_into_an_element_of_a_scalar_gives_the_error_of_php() {
    for mode in 0..3 {
        result_reachable(
            "App\\Defects\\ScalarContainerWorkflow",
            json!({ "arguments": [mode] }),
            &[],
            json!("Cannot use a scalar value as an array"),
            Verdict::Holds,
        );
    }
}

#[test]
fn write_that_the_model_does_not_know_stops_with_a_message() {
    let cases = [
        (3, "Cannot access offset of type Temporal\\Internal\\Transport\\CompletableResult on array", "The model does not use an object as an array key."),
        (4, "[] operator not supported for strings", "The model does not write into an element of a value that is not an array."),
    ];
    for (mode, message, reason) in cases {
        let settings = json!({ "arguments": [mode], "rules": { "Written": { "reachable": { "equals": [{ "result": [] }, { "value": message }] } } } });
        let error = format!("The check Written of the rule Written stops with an error: {reason}");
        let verdicts = |engine: &str| {
            crate::rules::verdicts(&checked("App\\Defects\\ScalarContainerWorkflow", &settings, engine).unwrap())
                .into_iter()
                .map(|(_, verdict, _, message)| (verdict, message.map(String::from)))
                .collect::<Vec<_>>()
        };
        assert_eq!([verdicts("model"), verdicts("run")], [vec![(Verdict::Error, Some(error))], vec![(Verdict::Holds, None)]], "{settings}");
    }
}

type Raised = (Verdict, Option<String>, Vec<String>, Vec<Value>);

fn php_error(class: &str, settings: &Value) -> [Raised; 2] {
    ["model", "run"].map(|engine| {
        let outcome = checked(class, settings, engine).unwrap().into_iter().find(|outcome| outcome.check == "StandardNoPhpError").unwrap();
        (outcome.verdict, outcome.message, outcome.values, outcome.trace.iter().map(|step| json!([step.events, step.commands])).collect())
    })
}

fn raised(status: &str, error: &str, steps: Vec<Value>) -> [Raised; 2] {
    let values = vec![format!("status = {status}"), format!("PHP error = {error}")];
    let found = (Verdict::Violated, Some("PHP raises an error in the workflow code.".to_string()), values, steps);
    [found.clone(), found]
}

#[test]
fn php_error_of_a_workflow_method_that_is_not_a_generator() {
    let message = "Cannot assign string to property App\\Defects\\PlainPhpErrorWorkflow::$count of type int";
    let previous = json!({ "class": "TypeError", "message": message, "previous": null });
    let failure = json!({ "class": "InvalidArgumentException", "message": message, "previous": previous });
    let steps = vec![json!([[{ "event": "start" }], [{ "command": "CompleteWorkflow", "failure": failure, "id": 1 }, { "command": "Ack" }]])];

    assert_eq!(
        php_error("App\\Defects\\PlainPhpErrorWorkflow", &json!({ "standard": true })),
        raised("failed", &format!("TypeError: {message} at workflows/Defects/PlainPhpErrorWorkflow.php:18"), steps)
    );
}

#[test]
fn php_error_before_the_first_yield() {
    let message = "Cannot assign string to property App\\Defects\\GeneratorPhpErrorWorkflow::$count of type int";
    let failure = json!({ "class": "TypeError", "message": message, "previous": null });
    let steps = vec![json!([[{ "event": "start", "arguments": [false] }], [{ "command": "Panic", "failure": failure, "id": 1 }, { "command": "Ack" }]])];

    assert_eq!(
        php_error("App\\Defects\\GeneratorPhpErrorWorkflow", &json!({ "arguments": [false], "standard": true })),
        raised("stuck", &format!("TypeError: {message} at workflows/Defects/GeneratorPhpErrorWorkflow.php:22"), steps)
    );
}

#[test]
fn php_error_after_a_yield() {
    let message = "Cannot assign string to property App\\Defects\\GeneratorPhpErrorWorkflow::$count of type int";
    let failure = json!({ "class": "TypeError", "message": message, "previous": null });
    let timer = json!({ "at": ["workflows/Defects/GeneratorPhpErrorWorkflow.php:20"], "command": "NewTimer", "id": 1, "milliseconds": 0, "seconds": 1 });
    let steps = vec![
        json!([[{ "event": "start", "arguments": [true] }], [timer, { "command": "Ack" }]]),
        json!([[{ "event": "reply", "id": 1, "ok": true, "value": [] }], [{ "command": "Panic", "failure": failure, "id": 2 }]]),
    ];

    assert_eq!(
        php_error("App\\Defects\\GeneratorPhpErrorWorkflow", &json!({ "arguments": [true], "standard": true })),
        raised("stuck", &format!("TypeError: {message} at workflows/Defects/GeneratorPhpErrorWorkflow.php:22"), steps)
    );
}

#[test]
fn php_error_in_a_signal_handler_that_is_not_a_generator() {
    let message = "Cannot assign string to property App\\Defects\\HandlerPhpErrorWorkflow::$count of type int";
    let result = json!({ "at": ["workflows/Defects/HandlerPhpErrorWorkflow.php:25"], "command": "CompleteWorkflow", "id": 1, "result": 0 });
    let steps = vec![
        json!([[{ "event": "start" }], [{ "command": "Ack" }]]),
        json!([[{ "event": "signal", "message": { "poke": [] } }], [{ "command": "Ack" }, result]]),
    ];

    assert_eq!(
        php_error("App\\Defects\\HandlerPhpErrorWorkflow", &json!({ "signals": { "poke": [[]] }, "standard": true })),
        raised("completed", &format!("TypeError: {message} at workflows/Defects/HandlerPhpErrorWorkflow.php:32"), steps)
    );
}

#[test]
fn php_error_in_an_update_handler_that_is_not_a_generator() {
    let message = "Cannot assign string to property App\\Defects\\HandlerPhpErrorWorkflow::$count of type int";
    let result = json!({ "at": ["workflows/Defects/HandlerPhpErrorWorkflow.php:25"], "command": "CompleteWorkflow", "id": 1, "result": 0 });
    let steps = vec![
        json!([[{ "event": "start" }], [{ "command": "Ack" }]]),
        json!([
            [{ "event": "update", "message": { "touch": [] }, "update": "update-1" }],
            [{ "command": "UpdateValidated", "update": "update-1" }, { "command": "UpdateCompleted", "result": null, "update": "update-1" }, result]
        ]),
    ];

    assert_eq!(
        php_error("App\\Defects\\HandlerPhpErrorWorkflow", &json!({ "updates": { "touch": [[]] }, "standard": true })),
        raised("completed", &format!("TypeError: {message} at workflows/Defects/HandlerPhpErrorWorkflow.php:39"), steps)
    );
}

#[test]
fn untyped_result_passes_through_as_an_unknown_value() {
    let rules = json!({ "ValueFound": { "reachable": { "equals": [{ "result": [] }, { "value": "x" }] } } });
    let model = checked("App\\Run\\UntypedPassWorkflow", &json!({ "rules": rules }), "model").unwrap();
    let run = checked("App\\Run\\UntypedPassWorkflow", &json!({ "rules": rules, "results": { "lookup": ["x"] } }), "run").unwrap();

    assert_eq!(
        [crate::rules::verdicts(&model), crate::rules::verdicts(&run)],
        [
            vec![(
                "ValueFound",
                Verdict::Error,
                false,
                Some(
                    "The rule ValueFound compares a value that the model does not know: {\"result\":[]}. The value comes from `$value = yield $stub->execute('lookup', []);` in UntypedPassWorkflow.php:19."
                )
            )],
            vec![("ValueFound", Verdict::Holds, true, None)]
        ]
    );
}

#[test]
fn php_error_in_a_query_handler() {
    let class = "App\\Defects\\HandlerPhpErrorWorkflow";
    let settings = json!({ "standard": true, "rules": { "Peek": { "never": { "equals": [{ "query": "peek" }, { "value": 5 }] } } } });
    let run = checked(class, &settings, "run")
        .unwrap()
        .into_iter()
        .find(|outcome| outcome.check == "StandardNoPhpError")
        .map(|outcome| (outcome.verdict, outcome.message, outcome.values));
    let error = "PHP error = TypeError: App\\Defects\\HandlerPhpErrorWorkflow::peek(): Return value must be of type int, string returned at workflows/Defects/HandlerPhpErrorWorkflow.php:47";

    assert_eq!(
        (checked(class, &settings, "model").err().map(|error| error.to_string()), run),
        (
            Some("Unsupported return of a value that can fail the return type in a condition in HandlerPhpErrorWorkflow.php:47.".into()),
            Some((Verdict::Violated, Some("PHP raises an error in the workflow code.".into()), vec!["status = running".to_string(), error.to_string()]))
        )
    );
}

#[test]
fn type_error_caught_inside_a_workflow_method_that_is_not_a_generator() {
    result_reachable("App\\Defects\\CaughtTypeErrorWorkflow", json!({ "arguments": [true] }), &[], json!(0), Verdict::Holds);
}

#[test]
fn message_of_an_unhandled_match() {
    let cases = [
        (json!(5), "Unhandled match case 5"),
        (json!(-7), "Unhandled match case -7"),
        (json!("abc"), "Unhandled match case 'abc'"),
        (json!("abcdefghijklmnopqrst"), "Unhandled match case 'abcdefghijklmno...'"),
        (json!(true), "Unhandled match case true"),
        (json!(false), "Unhandled match case false"),
        (json!(null), "Unhandled match case NULL"),
        (json!([1]), "Unhandled match case of type array"),
    ];
    for (value, message) in cases {
        result_reachable("App\\Defects\\UnhandledMatchWorkflow", json!({ "arguments": [value] }), &[], json!(message), Verdict::Holds);
    }
}

#[test]
fn message_of_an_unhandled_match_that_the_model_does_not_know() {
    let settings = json!({ "arguments": ["a\nb"], "rules": { "Matched": { "reachable": { "equals": [{ "result": [] }, { "value": "Unhandled match case 'a\\nb'" }] } } } });
    let error = "The check Matched of the rule Matched stops with an error: The model does not know the message of UnhandledMatchError for this value.";
    let verdicts = |engine: &str| {
        crate::rules::verdicts(&checked("App\\Defects\\UnhandledMatchWorkflow", &settings, engine).unwrap())
            .into_iter()
            .map(|(_, verdict, _, message)| (verdict, message.map(String::from)))
            .collect::<Vec<_>>()
    };

    assert_eq!([verdicts("model"), verdicts("run")], [vec![(Verdict::Error, Some(error.to_string()))], vec![(Verdict::Holds, None)]]);
}

#[test]
fn built_in_function_that_the_model_does_not_describe_is_an_assumption() {
    let settings = json!({ "arguments": ["a"], "standard": true });
    let error = |engine: &str| {
        let outcome = checked("App\\Run\\UnknownFunctionsWorkflow", &settings, engine)
            .unwrap()
            .into_iter()
            .find(|outcome| outcome.check == "StandardNoPhpError")
            .unwrap();
        (outcome.verdict, assumed(&outcome.assumptions, &outcome.library_calls))
    };
    let assumption = |name: &str, line: u32| format!("The model did not run {name}() in UnknownFunctionsWorkflow.php:{line}.");

    assert_eq!(
        (error("model"), error("run")),
        ((Verdict::Holds, vec![assumption("str_rot13", 16), assumption("str_rot13", 17), assumption("ucfirst", 17)]), (Verdict::Holds, vec![]))
    );
}

#[test]
fn integer_division_by_zero() {
    let failure = json!({ "class": "DivisionByZeroError", "message": "Division by zero", "previous": null });
    let steps = vec![json!([[{ "event": "start", "arguments": [2] }], [{ "command": "Panic", "failure": failure, "id": 1 }, { "command": "Ack" }]])];

    assert_eq!(
        php_error("App\\Defects\\IntegerDivisionWorkflow", &json!({ "arguments": [2], "standard": true })),
        raised("stuck", "DivisionByZeroError: Division by zero at workflows/Defects/IntegerDivisionWorkflow.php:16", steps)
    );
}

#[test]
fn integer_division_rounds_toward_zero() {
    result_reachable("App\\Defects\\IntegerDivisionWorkflow", json!({ "arguments": [-1] }), &[], json!(-2), Verdict::Holds);
}

#[test]
fn format_with_fewer_arguments_than_conversions() {
    let message = "3 arguments are required, 2 given";
    let previous = json!({ "class": "ArgumentCountError", "message": message, "previous": null });
    let failure = json!({ "class": "InvalidArgumentException", "message": message, "previous": previous });
    let steps = vec![json!([[{ "event": "start" }], [{ "command": "CompleteWorkflow", "failure": failure, "id": 1 }, { "command": "Ack" }]])];

    assert_eq!(
        php_error("App\\Defects\\ShortFormatWorkflow", &json!({ "standard": true })),
        raised("failed", &format!("ArgumentCountError: {message} at workflows/Defects/ShortFormatWorkflow.php:16"), steps)
    );
    result_reachable("App\\Defects\\CaughtShortFormatWorkflow", json!({}), &[], json!(message), Verdict::Holds);
}

#[test]
fn inspected_untyped_result_names_the_operation() {
    check_both_answers("App\\Run\\UntypedInspectedWorkflow", "$value === 'x'", 21);
}

#[test]
fn discarded_untyped_result_needs_no_results() {
    result_reachable("App\\Run\\UntypedDiscardedWorkflow", json!({}), &[], json!("done"), Verdict::Holds);
}

fn sent_lines(engine: &str, activity: &str) -> Value {
    sent("App\\Docblock\\LinesWorkflow", json!({}), engine, activity)
}

fn sent(class: &str, mut settings: Value, engine: &str, activity: &str) -> Value {
    settings["rules"] = json!({ "NeverCompletes": { "never": { "status": "completed" } } });
    let outcomes = checked(class, &settings, engine).unwrap();
    let commands = outcomes[0].trace.iter().flat_map(|step| step.commands.as_array().unwrap().clone());
    let sent: Vec<Value> =
        commands.filter(|command| command["command"] == "ExecuteActivity" && command["name"] == activity).map(|command| command["args"].clone()).collect();

    json!([outcomes[0].verdict, sent])
}

#[test]
fn docblock_list_of_a_promoted_property_gives_the_class_of_its_objects() {
    for engine in ["model", "run"] {
        assert_eq!(sent_lines(engine, "listed"), json!(["violated", [[{ "items": [{ "amount": 1 }] }]]]), "{engine}");
    }
}

#[test]
fn docblock_array_with_string_keys_gives_the_class_of_its_objects() {
    for engine in ["model", "run"] {
        assert_eq!(sent_lines(engine, "keyed"), json!(["violated", [[{ "items": { "first": { "amount": 2 } } }]]]), "{engine}");
    }
}

#[test]
fn docblock_nullable_list_gives_the_class_of_its_objects() {
    for engine in ["model", "run"] {
        assert_eq!(sent_lines(engine, "optional"), json!(["violated", [[{ "items": [{ "amount": 3 }] }], [{ "items": null }]]]), "{engine}");
    }
}

#[test]
fn docblock_list_of_lists_gives_arrays() {
    let settings = json!({ "arguments": [{ "pages": [] }], "rules": { "Completes": { "eventually": { "status": "completed" } } } });
    for engine in ["model", "run"] {
        assert_eq!(checked("App\\Docblock\\PagesWorkflow", &settings, engine).unwrap()[0].verdict, Verdict::Holds, "{engine}");
    }
}

#[test]
fn decoded_object_with_a_docblock_list_sends_its_elements_as_arrays() {
    let settings = json!({ "results": { "load": [{ "items": [{ "amount": 4 }] }] } });
    for engine in ["model", "run"] {
        assert_eq!(
            sent("App\\Docblock\\ForwardedLinesWorkflow", settings.clone(), engine, "listed"),
            json!(["violated", [[{ "items": [{ "amount": 4 }] }]]]),
            "{engine}"
        );
    }
}

#[test]
fn variadic_workflow_parameter_with_two_values_is_a_list() {
    let value = json!([true, false, false, false, true, 2, 3, true]);
    result_reachable("App\\Defects\\VariadicValuesWorkflow", json!({ "arguments": [1, 2] }), &[], value, Verdict::Holds);
}

#[test]
fn variadic_workflow_parameter_without_values_is_an_empty_list() {
    let value = json!([true, true, false, false, false, 0, 0, false]);
    result_reachable("App\\Defects\\VariadicValuesWorkflow", json!({ "arguments": [] }), &[], value, Verdict::Holds);
}

#[test]
fn variadic_parameters_of_handlers_are_lists() {
    let settings = json!({
        "maxMessages": 2,
        "signals": { "add": [[1, 2]] },
        "updates": { "put": [["a", 2]] },
        "rules": {
            "Handled": { "reachable": { "equals": [{ "result": [] }, { "value": [[true, 2, [1, 2], false], [true, 2]] }] } },
            "NoValues": { "reachable": { "equals": [{ "query": { "name": "peek", "arguments": [] } }, { "value": [true, 0, [], false] }] } },
            "TwoValues": { "reachable": { "equals": [{ "query": { "name": "peek", "arguments": [3, 4] } }, { "value": [true, 2, [3, 4], true] }] } }
        }
    });
    for engine in ["model", "run"] {
        let outcomes = checked("App\\Defects\\VariadicHandlersWorkflow", &settings, engine).unwrap();
        let holds = |name| (name, Verdict::Holds, true, None);
        assert_eq!(crate::rules::verdicts(&outcomes), [holds("Handled"), holds("NoValues"), holds("TwoValues")], "{engine}");
    }
}

#[test]
fn php_error_after_a_check_of_a_variadic_parameter() {
    let message = "Cannot assign string to property App\\Defects\\VariadicGateWorkflow::$count of type int";
    let previous = json!({ "class": "TypeError", "message": message, "previous": null });
    let failure = json!({ "class": "InvalidArgumentException", "message": message, "previous": previous });
    let steps =
        vec![json!([[{ "event": "start", "arguments": [1, 2] }], [{ "command": "CompleteWorkflow", "failure": failure, "id": 1 }, { "command": "Ack" }]])];

    assert_eq!(
        php_error("App\\Defects\\VariadicGateWorkflow", &json!({ "arguments": [1, 2], "standard": true })),
        raised("failed", &format!("TypeError: {message} at workflows/Defects/VariadicGateWorkflow.php:19"), steps)
    );
}

#[test]
fn default_constant_of_a_workflow_parameter() {
    result_reachable("App\\Defects\\EntryDefaultConstantWorkflow", json!({ "arguments": [] }), &[], json!([null, 11]), Verdict::Holds);
}

#[test]
fn message_of_an_unhandled_match_on_an_enum() {
    let settings = json!({ "arguments": [{ "name": "Large" }], "rules": { "Matched": { "reachable": { "equals": [{ "result": [] }, { "value": "Unhandled match case of type array" }] } } } });
    let error = "The rule Matched compares a value that the model does not know: {\"result\":[]}.";
    let outcomes = checked("App\\Defects\\UnhandledEnumMatchWorkflow", &settings, "model").unwrap();

    assert_eq!(crate::rules::verdicts(&outcomes), [("Matched", Verdict::Error, false, Some(error))]);
}

#[test]
fn null_operand_of_arithmetic_and_comparison() {
    result_reachable("App\\Defects\\NullOperandWorkflow", json!({ "arguments": [[]] }), &[], json!([1, 0, true, false]), Verdict::Holds);
}

#[test]
fn unhandled_match_on_an_enum_is_a_php_error() {
    let settings = json!({ "arguments": [{ "name": "Large" }], "standard": true });
    let outcome = checked("App\\Defects\\UncaughtEnumMatchWorkflow", &settings, "model")
        .unwrap()
        .into_iter()
        .find(|outcome| outcome.check == "StandardNoPhpError")
        .unwrap();

    assert_eq!(
        (outcome.verdict, outcome.values),
        (
            Verdict::Violated,
            vec!["status = stuck".to_string(), "PHP error = UnhandledMatchError: Opaque at workflows/Defects/UncaughtEnumMatchWorkflow.php:20".to_string()]
        )
    );
}

#[test]
fn instanceof_of_a_class_without_source_is_false() {
    let settings = json!({ "results": { "charge": [] }, "failures": { "charge": ["declined"] } });
    result_reachable("App\\Run\\AbsentNarrowedWorkflow", settings, &[], json!("failed"), Verdict::Holds);
}

#[test]
fn negated_instanceof_of_a_class_without_source_is_true() {
    let settings = json!({ "results": { "charge": [] }, "failures": { "charge": ["declined"] } });
    result_reachable("App\\Run\\AbsentNegatedWorkflow", settings, &[], json!("failed"), Verdict::Holds);
}

#[test]
fn instanceof_of_a_class_without_source_keeps_an_unknown_value_unknown() {
    let rules = json!({ "ValueFound": { "reachable": { "equals": [{ "result": [] }, { "value": "other" }] } } });
    let model = checked("App\\Run\\AbsentUnknownWorkflow", &json!({ "rules": rules }), "model").unwrap();
    let run = checked("App\\Run\\AbsentUnknownWorkflow", &json!({ "rules": rules, "results": { "lookup": ["x"] } }), "run").unwrap();

    assert_eq!(model[0].verdict, Verdict::Possible);
    check_both_answers("App\\Run\\AbsentUnknownWorkflow", "$value instanceof Vendor\\Missing\\ResponseException", 21);
    assert_eq!(crate::rules::verdicts(&run), vec![("ValueFound", Verdict::Holds, true, None)]);
}

#[test]
fn closure_argument_runs_in_another_routine() {
    result_reachable("App\\Run\\ClosureArgumentWorkflow", json!({ "arguments": [1] }), &[], json!(6), Verdict::Holds);
}

#[test]
fn closure_property_runs_in_another_routine() {
    result_reachable("App\\Run\\ClosurePropertyWorkflow", json!({ "arguments": ["Ann"] }), &[], json!("Hi Ann"), Verdict::Holds);
}

#[test]
fn call_dispatches_to_each_closure_that_reaches_it() {
    let rules = json!({ "NotTwo": { "never": { "equals": [{ "result": [] }, { "value": 2 }] } } });
    let settings = json!({ "results": { "flag": [true, false] }, "rules": rules });
    let (model, run) =
        (checked("App\\Run\\ClosureChoiceWorkflow", &settings, "model").unwrap(), checked("App\\Run\\ClosureChoiceWorkflow", &settings, "run").unwrap());

    assert_eq!(
        [crate::rules::verdicts(&model), crate::rules::verdicts(&run)],
        [
            vec![("NotTwo", Verdict::Violated, false, Some("The rule NotTwo is violated."))],
            vec![("NotTwo", Verdict::Violated, false, Some("The rule NotTwo is violated."))]
        ]
    );
}

#[test]
fn closure_with_a_reference_capture_runs_in_another_routine() {
    result_reachable("App\\Run\\ClosureReferenceWorkflow", json!({}), &[], json!(1), Verdict::Holds);
}

#[test]
fn generator_closure_runs_where_another_routine_yields_it() {
    result_reachable("App\\Run\\ClosureGeneratorWorkflow", json!({}), &[], json!(5), Verdict::Holds);
}

#[test]
fn closure_keeps_the_object_that_creates_it() {
    result_reachable("App\\Run\\ClosureThisWorkflow", json!({}), &[], json!(7), Verdict::Holds);
}

#[test]
fn generator_closure_that_another_routine_does_not_yield_is_refused() {
    let rules = json!({ "ValueFound": { "reachable": { "equals": [{ "result": [] }, { "value": 5 }] } } });
    let model = checked("App\\Run\\ClosureKeptGeneratorWorkflow", &json!({ "rules": rules }), "model").err();
    let run = checked("App\\Run\\ClosureKeptGeneratorWorkflow", &json!({ "rules": rules }), "run").unwrap();

    assert_eq!(
        model,
        Some(Error::Unsupported {
            reason: "Unsupported call of a generator closure from another function that does not yield the call".into(),
            file: "ClosureKeptGeneratorWorkflow.php".into(),
            line: 28,
            action: String::new(),
        })
    );
    assert_eq!(crate::rules::verdicts(&run), vec![("ValueFound", Verdict::Holds, true, None)]);
}

#[test]
fn property_gets_the_result_of_a_closure_parameter() {
    result_reachable("App\\Run\\ClosureStoredResultWorkflow", json!({}), &[], json!(4), Verdict::Holds);
}

fn original_message(mode: &str) -> Value {
    json!({ "arguments": [mode], "results": { "a": [], "Child": [] }, "failures": { "a": [{ "class": "ApplicationFailure", "message": "bad", "type": "", "nonRetryable": false }], "Child": [{ "class": "ApplicationFailure", "message": "down", "type": "", "nonRetryable": false }] } })
}

#[test]
fn original_message_of_an_activity_failure() {
    result_reachable("App\\Run\\OriginalMessageWorkflow", original_message("activity"), &[], json!(["", "bad", "", false]), Verdict::Holds);
}

#[test]
fn original_message_and_type_of_a_cause_in_a_variable() {
    result_reachable(
        "App\\Run\\FailureCauseWorkflow",
        json!({ "results": { "load": [] }, "failures": { "load": [{ "class": "ApplicationFailure", "message": "bad", "type": "", "nonRetryable": false }] } }),
        &[],
        json!(["bad", "", false]),
        Verdict::Holds,
    );
}

#[test]
fn original_message_of_a_child_workflow_failure() {
    result_reachable("App\\Run\\OriginalMessageWorkflow", original_message("child"), &[], json!(["", "down", "", false]), Verdict::Holds);
}

#[test]
fn original_message_of_a_canceled_failure() {
    result_reachable("App\\Run\\OriginalMessageWorkflow", original_message("canceled"), &[], json!(""), Verdict::Holds);
}

#[test]
fn original_message_of_a_created_application_failure() {
    result_reachable("App\\Run\\OriginalMessageWorkflow", original_message("created"), &[], json!("made here"), Verdict::Holds);
}

#[test]
fn static_property_that_no_code_changes_gives_its_default() {
    result_reachable("App\\Run\\StaticReadWorkflow", json!({}), &[], json!([3, "plain"]), Verdict::Holds);
}

#[test]
fn static_property_that_the_code_changes() {
    let rules = json!({ "ValueFound": { "reachable": { "equals": [{ "result": [] }, { "value": 0 }] } } });
    let model = checked("App\\Run\\StaticChangedWorkflow", &json!({ "rules": rules }), "model").unwrap();
    let run = checked("App\\Run\\StaticChangedWorkflow", &json!({ "rules": rules }), "run").unwrap();

    let message = "The rule ValueFound compares a value that the model does not know: {\"result\":[]}. The value comes from `return self::$visits;` in StaticChangedWorkflow.php:26.";
    assert_eq!(crate::rules::verdicts(&model), vec![("ValueFound", Verdict::Error, false, Some(message))]);
    assert_eq!(crate::rules::verdicts(&run), vec![("ValueFound", Verdict::Holds, true, None)]);
}

#[test]
fn named_arguments_of_an_activity_stub_follow_the_parameters() {
    let settings = json!({ "results": { "finish": [true] }, "rules": { "Starts": { "never": { "started": "finish" } } } });
    let steps = vec![json!([
        [{ "event": "start" }],
        [{ "args": ["a", 2, true, 9], "at": ["workflows/Run/NamedStubWorkflow.php:20"], "command": "ExecuteActivity", "id": 1, "name": "finish", "wait": false }, { "command": "Ack" }]
    ])];
    let expected = (Verdict::Violated, Some("The rule Starts is violated.".to_string()), steps);

    assert_eq!(witnesses("App\\Run\\NamedStubWorkflow", &settings), [expected.clone(), expected]);
}

fn named_refusal(class: &str, reason: &str, run_verdict: (Verdict, Option<&str>)) {
    let rules = json!({ "Starts": { "never": { "started": "finish" } } });
    let settings = json!({ "results": { "finish": [true] }, "rules": rules });
    let model = checked(class, &settings, "model").err();
    let run = checked(class, &settings, "run").unwrap();

    assert_eq!(
        model,
        Some(Error::Unsupported { reason: reason.into(), file: format!("{}.php", class.rsplit('\\').next().unwrap()), line: 20, action: String::new() })
    );
    assert_eq!(crate::rules::verdicts(&run), vec![("Starts", run_verdict.0, run_verdict.1.is_none(), run_verdict.1)]);
}

#[test]
fn named_argument_that_the_activity_does_not_declare_is_refused() {
    named_refusal(
        "App\\Run\\NamedUnknownWorkflow",
        "Unsupported named argument $retries that the method does not declare",
        (Verdict::Violated, Some("The rule Starts is violated.")),
    );
}

#[test]
fn variable_at_a_parameter_that_is_not_by_reference_is_an_assumption() {
    let settings = json!({ "arguments": ["https://host/a"], "standard": true });
    let error = |engine: &str| {
        let outcome =
            checked("App\\Run\\ReplacedTextWorkflow", &settings, engine).unwrap().into_iter().find(|outcome| outcome.check == "StandardNoPhpError").unwrap();
        (outcome.verdict, assumed(&outcome.assumptions, &outcome.library_calls))
    };
    let assumption = "The model did not run preg_replace() in ReplacedTextWorkflow.php:16.";

    assert_eq!((error("model"), error("run")), ((Verdict::Holds, vec![assumption.to_string()]), (Verdict::Holds, vec![])));
}

#[test]
fn named_arguments_that_overwrite_or_do_not_exist_raise_the_error_of_php() {
    let overwrites = |name: &str| format!("Named parameter ${name} overwrites previous argument");
    let value = json!([
        overwrites("b"),
        overwrites("b"),
        overwrites("b"),
        overwrites("a"),
        "Unknown named parameter $c",
        overwrites("a"),
        overwrites("a"),
        overwrites("x"),
        overwrites("count")
    ]);
    result_reachable("App\\Defects\\NamedBindingWorkflow", json!({}), &[], value, Verdict::Holds);
}

#[test]
fn argument_unpacking_with_text_keys_binds_by_name() {
    result_reachable("App\\Defects\\NamedSpreadWorkflow", json!({}), &[], json!([12, 13, 45, 67, 89]), Verdict::Holds);
}

#[test]
fn uncaught_named_argument_that_overwrites_is_a_php_error() {
    let message = "Named parameter $b overwrites previous argument";
    let failure = json!({ "class": "Error", "message": message, "previous": null });
    let timer = json!({ "at": ["workflows/Defects/UncaughtNamedWorkflow.php:17"], "command": "NewTimer", "id": 1, "milliseconds": 0, "seconds": 1 });
    let steps = vec![
        json!([[{ "event": "start" }], [timer, { "command": "Ack" }]]),
        json!([[{ "event": "reply", "id": 1, "ok": true, "value": [] }], [{ "command": "Panic", "failure": failure, "id": 2 }]]),
    ];

    assert_eq!(
        php_error("App\\Defects\\UncaughtNamedWorkflow", &json!({ "standard": true })),
        raised("stuck", &format!("Error: {message} at workflows/Defects/UncaughtNamedWorkflow.php:19"), steps)
    );
}

#[test]
fn condition_reads_a_typed_property_that_the_routine_assigns_before_the_await() {
    result_reachable("App\\Run\\ConditionAssignedWorkflow", json!({ "signals": { "go": [[]] } }), &[], json!("ready"), Verdict::Holds);
}

#[test]
fn condition_reads_a_typed_property_before_its_initialization() {
    let message = "Typed property App\\Run\\ConditionUnassignedWorkflow::$ready must not be accessed before initialization";
    let failure = json!({ "class": "Error", "message": message, "previous": null });
    let steps = vec![json!([[{ "event": "start" }], [{ "command": "Panic", "failure": failure, "id": 1 }, { "command": "Ack" }]])];

    assert_eq!(
        php_error("App\\Run\\ConditionUnassignedWorkflow", &json!({ "signals": { "go": [[]] }, "standard": true })),
        raised("stuck", &format!("Error: {message} at workflows/Run/ConditionUnassignedWorkflow.php:20"), steps)
    );
}

#[test]
fn static_property_of_a_parent_and_a_trait_in_the_workflow_file_gives_its_default() {
    result_reachable("App\\Run\\StaticInheritedWorkflow", json!({}), &[], json!([1, "p"]), Verdict::Holds);
}

#[test]
fn decoded_and_new_elements_of_a_documented_list_go_out_together() {
    let settings = json!({ "results": { "load": [{ "lines": [{ "amount": 4 }] }] } });
    for engine in ["model", "run"] {
        assert_eq!(
            sent("App\\Docblock\\AppendedLinesWorkflow", settings.clone(), engine, "store"),
            json!(["violated", [[{ "lines": [{ "amount": 4 }, { "amount": 5 }] }]]]),
            "{engine}"
        );
    }
}

#[test]
fn nullsafe_property_of_null_is_false_in_a_condition() {
    let value = json!(["slow", null, true, 2, false]);
    result_reachable("App\\Defects\\NullsafeConditionWorkflow", json!({ "arguments": [null] }), &[], value, Verdict::Holds);
}

#[test]
fn timer_with_a_static_string_property_sends_its_interval() {
    let settings = json!({ "rules": { "NeverEnds": { "never": "finished" } } });
    let timer = json!({ "at": ["workflows/Run/StaticIntervalWorkflow.php:19"], "command": "NewTimer", "id": 1, "milliseconds": 0, "seconds": 14400 });
    for engine in ["model", "run"] {
        let outcomes = checked("App\\Run\\StaticIntervalWorkflow", &settings, engine).unwrap();

        assert_eq!(serde_json::to_value(&outcomes[0].trace[0].commands).unwrap(), json!([timer, { "command": "Ack" }]));
    }
}

#[test]
fn array_filter_without_a_callback_keeps_the_true_values_with_their_keys() {
    let settings = json!({ "arguments": ["a", "0", "b"] });

    result_reachable("App\\Run\\FilteredWithoutCallbackWorkflow", settings, &[], json!([{ "0": "a", "2": "b" }, [0, 2]]), Verdict::Holds);
}

#[test]
fn private_method_that_no_code_calls_gives_no_type_to_a_property() {
    result_reachable("App\\Run\\UncalledStepWorkflow", json!({}), &[], json!("done"), Verdict::Holds);
}

#[test]
fn throwable_from_coalesce_of_two_failures_fits_a_throwable_parameter() {
    result_reachable("App\\Run\\CoalescedFailureWorkflow", json!({ "arguments": [true] }), &[], json!("inner"), Verdict::Holds);
}

fn no_argument(name: &str, method: &str, place: &str) -> String {
    format!("The tool has no value for the argument ${name} of {method} in {place}. It takes the argument as a value that the model does not know.")
}

fn no_result(name: &str, place: &str) -> String {
    format!("The tool has no value for the result of {name} in {place}. It takes the result as a value that the model does not know.")
}

fn unknown_value(class: &str, model: Value, run: Value, assumptions: &[&str]) {
    let path = |mut settings: Value, engine: &str| {
        settings["rules"] = json!({ "NeverDone": { "never": { "equals": [{ "result": [] }, { "value": "done" }] } } });
        let outcome = checked(class, &settings, engine).unwrap().remove(0);
        let mut commands: Vec<Value> = outcome.trace.iter().flat_map(|step| step.commands.as_array().unwrap().clone()).collect();
        for command in &mut commands {
            command.as_object_mut().unwrap().remove("args");
            command.as_object_mut().unwrap().remove("at");
        }
        (outcome.verdict, commands, assumed(&outcome.assumptions, &outcome.library_calls))
    };
    let (model, run) = (path(model, "model"), path(run, "run"));

    assert_eq!((&model.0, &model.1), (&Verdict::Violated, &run.1));
    assert_eq!((model.2, run.0, run.2), (assumptions.iter().map(ToString::to_string).collect(), Verdict::Violated, vec![]));
}

#[test]
fn trait_alias_calls_the_method_of_the_trait() {
    result_reachable("App\\Run\\TraitAliasWorkflow", json!({ "arguments": ["ann"] }), &[], json!(["own ann", "hello ann"]), Verdict::Holds);
}

#[test]
fn argument_without_a_value_goes_to_an_activity_as_an_unknown_value() {
    let assumption = no_argument("x", "App\\Run\\UnknownArgumentWorkflow::run()", "UnknownArgumentWorkflow.php:16");

    unknown_value("App\\Run\\UnknownArgumentWorkflow", json!({}), json!({ "arguments": ["a"] }), &[&assumption]);
}

#[test]
fn result_without_a_value_is_an_unknown_value() {
    let results = json!({ "results": { "price": [2.5] } });

    unknown_value("App\\Run\\UnvaluedResultWorkflow", json!({}), results, &[&no_result("price", "UnvaluedResultWorkflow.php:25")]);
}

#[test]
fn type_alternatives_of_a_result_without_a_value_are_an_unknown_value() {
    let results = json!({ "results": { "price": [2.5] } });

    unknown_value("App\\Run\\UnvaluedResultWorkflow", json!({ "alternatives": "types" }), results, &[&no_result("price", "UnvaluedResultWorkflow.php:25")]);
}

#[test]
fn unknown_value_fits_the_declared_type_of_its_place() {
    let assumption = |value: &str, line: u32, name: &str| {
        format!("The tool does not know the value of {value} in UnknownTypedValueWorkflow.php:{line}. It assumes that the value fits the type {name}.")
    };
    let assumptions = [
        assumption("the property App\\Run\\UnknownTypedValueWorkflow::$count", 20, "int"),
        assumption("the argument $value of App\\Run\\UnknownTypedValueWorkflow::twice()", 21, "int"),
        assumption("the result of App\\Run\\UnknownTypedValueWorkflow::twice()", 28, "string"),
        "The model did not run json_decode() in UnknownTypedValueWorkflow.php:28.".to_string(),
    ];

    unknown_value("App\\Run\\UnknownTypedValueWorkflow", json!({}), json!({ "results": { "load": [4] } }), &assumptions.each_ref().map(String::as_str));
}

fn unknown_places(class: &str, values: &[(&str, u32)]) {
    let texts: Vec<String> = values
        .iter()
        .map(|(value, line)| format!("The tool does not know {value} in {class}.php:{line}. It takes the result as a value that the model does not know."))
        .collect();

    unknown_value(&format!("App\\Run\\{class}"), json!({}), json!({}), &texts.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn text_of_an_object_is_an_unknown_value() {
    unknown_places("UnknownTextWorkflow", &[36, 37, 38, 39, 41].map(|line| ("the text of the App\\Run\\TextLabel object", line)));
}

#[test]
fn property_of_a_promise_is_an_unknown_value() {
    unknown_places("PromisePropertyWorkflow", &[("the value of the property $cursor of a promise", 19)]);
}

#[test]
fn method_of_an_object_in_a_variable_that_also_holds_a_promise_gives_an_unknown_value() {
    unknown_places("AmbiguousOwnerWorkflow", &[("the result of name()", 31)]);
}

#[test]
fn clone_of_a_project_object_is_known() {
    unknown_places("ClonedObjectWorkflow", &[]);
}

#[test]
fn constant_that_the_tool_does_not_evaluate_is_an_unknown_value() {
    let default = "the default value of the property App\\Run\\UnknownConstantWorkflow::$text";

    unknown_places("UnknownConstantWorkflow", &[("the value of the static property $label", 24), ("the value of the constant NAME", 25), (default, 19)]);
}

#[test]
fn count_of_an_unknown_value_is_an_unknown_value() {
    let assumptions = ["The model did not run json_decode() in UnknownCountWorkflow.php:26.", "The model did not run count() in UnknownCountWorkflow.php:26."];

    unknown_value("App\\Run\\UnknownCountWorkflow", json!({}), json!({}), &assumptions);
}

#[test]
fn returned_result_of_the_type_mixed_is_an_unknown_value() {
    let outcomes = checked("App\\Run\\ReturnedMixedResultWorkflow", &json!({ "standard": true }), "model").unwrap();

    assert_eq!(outcomes[0].assumptions, [no_result("lookup", "ReturnedMixedResultWorkflow.php:25")]);
}

#[test]
fn array_with_an_unknown_key_is_an_unknown_value() {
    let settings = json!({ "rules": { "Ends": { "never": "finished" } } });
    let results = ["model", "run"].map(|engine| {
        let outcome = checked("App\\Run\\UnknownKeyWorkflow", &settings, engine).unwrap().remove(0);
        (outcome.verdict, outcome.trace.last().unwrap().commands[0]["result"].clone())
    });

    assert_eq!(results, [(Verdict::Violated, json!({ "constant": "Opaque" })), (Verdict::Violated, json!({ "61": 1, "62": 2 }))]);
}

#[test]
fn result_with_keys_in_an_order_and_the_first_key() {
    let is = |path: Value, value: Value| json!({ "reachable": { "equals": [{ "result": path }, { "value": value }] } });
    let rules = json!({
        "Sorted": is(json!(["0"]), json!({ "C": 3, "a": 1, "b": 1 })),
        "Reversed": is(json!(["1"]), json!({ "10": "x", "9": "y", "-1": "z" })),
        "KeyList": is(json!(["2"]), json!(["C", "a", "b"])),
        "First": is(json!(["3"]), json!(10)),
    });
    let settings = json!({ "arguments": [1], "rules": rules });
    let verdicts = |engine: &str| {
        let outcomes = checked("App\\Constructs\\SortedResultWorkflow", &settings, engine).unwrap();
        outcomes.into_iter().map(|outcome| (outcome.check, outcome.verdict)).collect::<Vec<_>>()
    };
    let expected = ["Sorted", "Reversed", "KeyList", "First"].map(|check| (check.to_string(), Verdict::Holds));

    assert_eq!((verdicts("model"), verdicts("run")), (expected.to_vec(), expected.to_vec()));
}
