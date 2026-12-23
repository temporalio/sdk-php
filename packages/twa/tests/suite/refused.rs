use crate::engines::checked;
use crate::rules::verdicts;
use crate::support::{options, project};
use serde_json::{Value, json};
use twa::{Engine, Error, Outcome, Project, Verdict};

const UNPACKING: &str = "App\\Refused\\UnpackingWorkflow";

fn run_engine_outcomes(class: &str, mut settings: Value) -> Vec<Outcome> {
    settings["engine"] = json!("run");
    let temp = twa::temp_directory("refused").unwrap();
    let directory = temp.join("output");
    let outcomes = twa::check(&Project::open(&project()).unwrap(), class, &options(settings), &directory).unwrap();
    assert!(!directory.exists());
    std::fs::remove_dir_all(&temp).unwrap();

    outcomes
}

fn engines(outcomes: &[Outcome]) -> Vec<Engine> {
    outcomes.iter().map(|outcome| outcome.engine).collect()
}

fn refusal(class: &str, settings: Value) -> Option<String> {
    checked(class, &settings, "run").err().map(|error| error.to_string())
}

fn unpacking(rules: Value) -> Value {
    json!({ "arguments": ["A", "B", 10], "failures": { "deposit": ["closed"] }, "rules": rules })
}

#[test]
fn workflow_with_argument_unpacking_is_checked_by_the_run_engine() {
    let rules = json!({
        "Moves": { "when": { "condition": { "status": "completed" }, "then": { "equals": [{ "property": ["moved"] }, { "value": 10 }] } } },
        "ReturnsTheAmount": { "reachable": { "equals": [{ "result": [] }, { "value": 10 }] } },
        "WithdrawsTheAmount": { "when": { "condition": { "started": "withdraw" }, "then": { "calledWith": { "name": "withdraw", "arguments": ["A", "ref", 10] } } } }
    });

    let outcomes = run_engine_outcomes(UNPACKING, unpacking(rules));

    assert_eq!(
        (verdicts(&outcomes), engines(&outcomes)),
        (
            vec![
                ("Moves", Verdict::Holds, true, None),
                ("MovesApplies", Verdict::Holds, true, None),
                ("ReturnsTheAmount", Verdict::Holds, true, None),
                ("WithdrawsTheAmount", Verdict::Holds, true, None),
                ("WithdrawsTheAmountApplies", Verdict::Holds, true, None),
            ],
            vec![Engine::Run; 5]
        )
    );
}

#[test]
fn violated_rule_of_the_run_engine_has_a_trace() {
    let outcomes = run_engine_outcomes(UNPACKING, unpacking(json!({ "NeverFails": { "never": { "status": "failed" } } })));

    assert_eq!(
        serde_json::to_value(&outcomes).unwrap(),
        json!([{
            "rule": "NeverFails",
            "check": "NeverFails",
            "passed": false,
            "verdict": "violated",
            "message": "The rule NeverFails is violated.",
            "values": ["status = failed"],
            "trace": [
                {
                    "status": "running",
                    "events": [{ "event": "start", "arguments": ["A", "B", 10] }],
                    "commands": [{ "args": ["A", "ref", 10], "command": "ExecuteActivity", "id": 1, "name": "withdraw", "wait": false }, { "command": "Ack" }]
                },
                {
                    "status": "running",
                    "events": [{ "event": "reply", "id": 1, "ok": true, "value": null }],
                    "commands": [{ "args": ["B", "ref", 10], "command": "ExecuteActivity", "id": 2, "name": "deposit", "wait": false }]
                },
                {
                    "status": "failed",
                    "events": [{
                        "error": { "class": "ActivityFailure", "message": "", "previous": { "class": "ApplicationFailure", "message": "closed", "previous": null } },
                        "event": "reply",
                        "id": 2,
                        "ok": false
                    }],
                    "commands": [{
                        "command": "CompleteWorkflow",
                        "failure": { "class": "ActivityFailure", "message": "", "previous": { "class": "ApplicationFailure", "message": "closed", "previous": null } },
                        "id": 3
                    }]
                }
            ],
            "engine": "run"
        }])
    );
}

#[test]
fn standard_checks_of_the_run_engine() {
    let outcomes = run_engine_outcomes(UNPACKING, json!({ "arguments": ["A", "B", 10], "standard": true }));

    assert_eq!(
        (verdicts(&outcomes), engines(&outcomes)),
        (
            vec![
                ("StandardCanFinish", Verdict::Holds, true, None),
                ("StandardFinishes", Verdict::Holds, true, None),
                ("StandardNoOpenOperationAtTheEnd", Verdict::Holds, true, None),
                ("StandardNoPhpError", Verdict::Holds, true, None),
                ("StandardHandlersFinishAtTheEnd", Verdict::Holds, true, None),
                ("StandardStarts_withdraw", Verdict::Holds, true, None),
                ("StandardStarts_deposit", Verdict::Holds, true, None),
            ],
            vec![Engine::Run; 7]
        )
    );
}

#[test]
fn workflow_with_a_vendor_function_is_checked_by_the_run_engine() {
    let rules = json!({
        "UpperName": { "reachable": { "calledWith": { "name": "reserveCar", "arguments": ["ANN"] } } },
        "Compensates": { "when": { "condition": { "status": "failed" }, "then": { "completed": "cancelCar" } } },
        "NeverCompensates": { "never": { "started": "cancelCar" } }
    });

    let outcomes =
        run_engine_outcomes("App\\Refused\\VendorFunctionWorkflow", json!({ "arguments": ["ann"], "failures": { "bookHotel": ["full"] }, "rules": rules }));

    assert_eq!(
        (verdicts(&outcomes), engines(&outcomes), outcomes[3].trace.len()),
        (
            vec![
                ("UpperName", Verdict::Holds, true, None),
                ("Compensates", Verdict::Holds, true, None),
                ("CompensatesApplies", Verdict::Holds, true, None),
                ("NeverCompensates", Verdict::Violated, false, Some("The rule NeverCompensates is violated.")),
            ],
            vec![Engine::Run; 4],
            3
        )
    );
}

#[test]
fn model_engine_keeps_the_refusal() {
    let error = checked(UNPACKING, &unpacking(json!({})), "model").err();

    assert_eq!(
        error,
        Some(Error::Unsupported {
            reason: "Unsupported argument unpacking".into(),
            file: "UnpackingWorkflow.php".into(),
            line: 29,
            action: "To check this code, give the option \"engine\": \"run\".".into(),
        })
    );
}

#[test]
fn search_stops_at_the_path_limit() {
    let rules = json!({ "NeverStuck": { "never": { "status": "stuck" } }, "Runs": { "reachable": { "status": "running" } } });
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "failures": { "withdraw": ["no funds"], "deposit": ["closed"] }, "rules": rules });

    let outcomes = twa::run(&Project::open(&project()).unwrap(), "App\\MoneyTransferWorkflow", &options(settings), 2).unwrap();

    assert_eq!(
        verdicts(&outcomes),
        [("NeverStuck", Verdict::Undetermined, false, Some("The search stops after 2 paths.")), ("Runs", Verdict::Holds, true, None)]
    );
}

#[test]
fn workflow_task_that_does_not_end() {
    assert_eq!(
        refusal("App\\Run\\EndlessLoopWorkflow", json!({ "rules": { "Ends": { "eventually": "finished" } } })),
        Some("The workflow task does not end.".into())
    );
}

#[test]
fn workflow_task_that_waits_longer_than_the_limit() {
    let settings = json!({ "rules": { "Awake": { "reachable": { "equals": [{ "result": [] }, { "value": "awake" }] } } } });

    assert_eq!(verdicts(&checked("App\\Run\\SleepingWorkflow", &settings, "run").unwrap()), [("Awake", Verdict::Holds, true, None)]);
}

#[test]
fn local_activity() {
    let rules = json!({
        "Greets": { "reachable": { "equals": [{ "result": [] }, { "value": "greet" }] } },
        "Fails": { "reachable": { "status": "failed" } },
        "NoLostAttempt": { "never": { "greater": [{ "executed": "greet" }, { "value": 1 }] } }
    });
    let settings = json!({ "arguments": ["Ann"], "failures": { "greet": ["down"] }, "lostAttempts": 1, "rules": rules });

    assert_eq!(
        verdicts(&checked("App\\Run\\LocalActivityWorkflow", &settings, "run").unwrap()),
        [("Greets", Verdict::Holds, true, None), ("Fails", Verdict::Holds, true, None), ("NoLostAttempt", Verdict::Holds, true, None)]
    );
}

#[test]
fn query() {
    let settings = json!({ "signals": { "done": [[]] }, "rules": { "Ends": { "eventually": "finished" } } });

    assert_eq!(
        refusal("App\\Run\\QueryWorkflow", settings),
        Some("The workflow has no signal done in the option signals. Change or remove done. Available names: finish.".into())
    );
}

#[test]
fn formula_of_the_model() {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "invariants": { "Runs": "Status = \"running\"" } });

    assert_eq!(refusal("App\\MoneyTransferWorkflow", settings), Some("The run engine does not check the formula Runs. Write it as a rule.".into()));
}

#[test]
fn run_ends_at_continue_as_new() {
    let settings = json!({ "arguments": [1, 2], "rules": { "Continues": { "eventually": { "status": "continued" } }, "Ends": { "always": { "not": { "status": "completed" } } } } });

    let outcomes = checked("App\\ContinueAsNewWorkflow", &settings, "run").unwrap();

    assert_eq!(verdicts(&outcomes), [("Continues", Verdict::Holds, true, None), ("Ends", Verdict::Holds, true, None)]);
}

#[test]
fn batch_size_zero() {
    assert_eq!(
        refusal(
            "App\\MoneyTransferWorkflow",
            json!({ "arguments": ["A", "B", "ref", 10], "rules": { "Ends": { "given": { "batchSize": 0 }, "eventually": "finished" } } })
        ),
        Some("The option batchSize must be 1 or more.".into())
    );
}

#[test]
fn operation_that_no_run_starts() {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "rules": { "Refunds": { "reachable": { "started": "refund" } } } });

    assert_eq!(
        refusal("App\\MoneyTransferWorkflow", settings),
        Some("The workflow has no activity or child workflow refund in the rule Refunds. Change or remove refund. Available names: deposit, withdraw.".into())
    );
}

#[test]
fn workflow_that_prints() {
    let settings = json!({ "signals": { "finish": [[]] }, "rules": { "Completes": { "reachable": { "equals": [{ "result": [] }, { "value": "done" }] } } } });

    assert_eq!(verdicts(&checked("App\\Run\\NoisyWorkflow", &settings, "run").unwrap()), [("Completes", Verdict::Holds, true, None)]);
}

#[test]
fn metadata_commands() {
    let outcomes = checked("App\\Run\\MetadataWorkflow", &json!({ "rules": { "NeverEnds": { "never": "finished" } } }), "run").unwrap();

    assert_eq!(
        serde_json::to_value(&outcomes[0].trace[0].commands).unwrap(),
        json!([
            { "at": ["workflows/Run/MetadataWorkflow.php:18"], "command": "UpsertWorkflowSearchAttributes", "id": 1, "searchAttributes": { "CustomerName": "Ann" } },
            { "at": ["workflows/Run/MetadataWorkflow.php:19"], "command": "UpsertWorkflowTypedSearchAttributes", "id": 2, "searchAttributes": { "Kind": { "operation": "set", "type": "keyword", "value": "order" } } },
            { "at": ["workflows/Run/MetadataWorkflow.php:20"], "command": "UpsertMemo", "id": 3, "memo": { "note": "first" } },
            { "at": ["workflows/Run/MetadataWorkflow.php:21"], "command": "NewTimer", "id": 4, "milliseconds": 0, "seconds": 1 },
            { "command": "Ack" }
        ])
    );
}

const NEXUS: &str = "App\\Run\\NexusOperationWorkflow";

#[test]
fn nexus_operation() {
    let rules = json!({
        "Greets": { "reachable": { "equals": [{ "result": ["1"] }, { "value": "Hello Ann" }] } },
        "SyncStart": { "reachable": { "equals": [{ "result": ["0", "async"] }, { "value": false }] } },
        "AsyncStart": { "reachable": { "equals": [{ "result": ["0", "async"] }, { "value": true }] } },
        "Fails": { "reachable": { "status": "failed" } }
    });
    let settings = json!({ "arguments": ["Ann"], "results": { "hello": ["Hello Ann"] }, "failures": { "hello": ["down"] }, "rules": rules });

    assert_eq!(
        verdicts(&checked(NEXUS, &settings, "run").unwrap()),
        [
            ("Greets", Verdict::Holds, true, None),
            ("SyncStart", Verdict::Holds, true, None),
            ("AsyncStart", Verdict::Holds, true, None),
            ("Fails", Verdict::Holds, true, None)
        ]
    );
}

#[test]
fn nexus_operation_counts_one_time() {
    let settings = json!({ "arguments": ["Ann"], "results": { "hello": ["Hello Ann"] }, "maxOperations": 1, "rules": { "Completes": { "reachable": { "status": "completed" } } } });

    assert_eq!(verdicts(&checked(NEXUS, &settings, "run").unwrap()), [("Completes", Verdict::Holds, true, None)]);
}

#[test]
fn nexus_operation_without_a_result() {
    assert_eq!(refusal(NEXUS, json!({ "arguments": ["Ann"] })), Some("Set the results of hello. Give the option \"results\": {\"hello\": [<result>]}.".into()));
}

const TYPED: &str = "App\\Run\\TypedValuesWorkflow";

fn typed_result(settings: Value) -> Result<Value, Error> {
    let mut settings = settings;
    settings["rules"] = json!({ "NeverEnds": { "never": "finished" } });
    let outcomes = checked(TYPED, &settings, "run")?;

    Ok(outcomes[0].trace.last().map(|step| step.commands.clone()).unwrap_or_default())
}

#[test]
fn values_of_binary_and_protobuf_types() {
    let settings = json!({ "arguments": ["abc", { "data": "eHl6" }], "results": { "archive": ["zip"] } });

    assert_eq!(typed_result(settings).unwrap(), json!([{ "command": "CompleteWorkflow", "id": 3, "result": ["abc", "xyz", "id", 1, "zip"] }]));
}

#[test]
fn activity_result_that_the_options_must_give() {
    assert_eq!(
        typed_result(json!({ "arguments": ["abc", { "data": "eHl6" }] })).err(),
        Some(Error::Project("The activity archive needs a result in the options. Give the option \"results\": {\"archive\": [<result>]}.".into()))
    );
}

#[test]
fn binary_value_that_is_not_a_string() {
    assert_eq!(
        typed_result(json!({ "arguments": [{ "data": "abc" }, { "data": "eHl6" }], "results": { "archive": ["zip"] } })).err(),
        Some(Error::Project("The value of the type Temporal\\DataConverter\\Bytes must be a string".into()))
    );
}

fn result_rule(value: Value) -> Value {
    json!({ "rules": { "Correct": { "reachable": { "equals": [{ "result": [] }, { "value": value }] } } } })
}

#[test]
fn name_that_is_not_valid_utf8_is_refused_by_the_model() {
    assert_eq!(
        checked("App\\Refused\\InvalidNameWorkflow", &result_rule(json!(1)), "model").map_err(|error| error.to_string()).err(),
        Some("Unsupported text that is not valid UTF-8 in InvalidNameWorkflow.php:18. To check this code, give the option \"engine\": \"run\".".into())
    );
}

#[test]
fn name_that_is_not_valid_utf8_keeps_its_php_value_in_the_run_engine() {
    let outcomes = checked("App\\Refused\\InvalidNameWorkflow", &result_rule(json!(1)), "run").unwrap();

    assert_eq!(verdicts(&outcomes), [("Correct", Verdict::Holds, true, None)]);
}

#[test]
fn text_that_is_not_valid_utf8_is_refused_by_the_model() {
    assert_eq!(
        checked("App\\Refused\\InvalidTextWorkflow", &result_rule(json!(false)), "model").map_err(|error| error.to_string()).err(),
        Some("Unsupported text that is not valid UTF-8 in InvalidTextWorkflow.php:19. To check this code, give the option \"engine\": \"run\".".into())
    );
}

#[test]
fn text_that_is_not_valid_utf8_keeps_its_php_value_in_the_run_engine() {
    let outcomes = checked("App\\Refused\\InvalidTextWorkflow", &result_rule(json!(false)), "run").unwrap();

    assert_eq!(verdicts(&outcomes), [("Correct", Verdict::Holds, true, None)]);
}

#[test]
fn escaped_text_that_is_not_valid_utf8_is_refused_by_the_model() {
    assert_eq!(
        checked("App\\Refused\\EscapedTextWorkflow", &result_rule(json!(false)), "model").map_err(|error| error.to_string()).err(),
        Some("Unsupported text that is not valid UTF-8 in EscapedTextWorkflow.php:19. To check this code, give the option \"engine\": \"run\".".into())
    );
}

#[test]
fn escaped_text_that_is_not_valid_utf8_keeps_its_php_value_in_the_run_engine() {
    let outcomes = checked("App\\Refused\\EscapedTextWorkflow", &result_rule(json!(false)), "run").unwrap();

    assert_eq!(verdicts(&outcomes), [("Correct", Verdict::Holds, true, None)]);
}

#[test]
fn property_name_that_is_not_valid_utf8_is_refused_by_the_model() {
    assert_eq!(
        checked("App\\Refused\\InvalidPropertyWorkflow", &result_rule(json!(1)), "model").map_err(|error| error.to_string()).err(),
        Some("Unsupported text that is not valid UTF-8 in InvalidPropertyWorkflow.php:14. To check this code, give the option \"engine\": \"run\".".into())
    );
}

#[test]
fn check_without_the_engine_option_keeps_the_refusal() {
    let directory = twa::temp_directory("refused").unwrap();

    let error = twa::check(&Project::open(&project()).unwrap(), UNPACKING, &options(unpacking(json!({}))), &directory).err();
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!(
        error,
        Some(Error::Unsupported {
            reason: "Unsupported argument unpacking".into(),
            file: "UnpackingWorkflow.php".into(),
            line: 29,
            action: "To check this code, give the option \"engine\": \"run\".".into(),
        })
    );
}

fn kind_refusal(class: &str, engine: &str) -> Option<String> {
    checked(class, &result_rule(json!(1)), engine).err().map(|error| error.to_string())
}

#[test]
fn interface_as_the_workflow_is_refused_with_its_classes() {
    assert_eq!(
        kind_refusal("App\\Kinds\\TimerContract", "model"),
        Some(
            "The class App\\Kinds\\TimerContract is an interface. Give a concrete class that implements it. Concrete classes: App\\Kinds\\ContractWorkflow."
                .into()
        )
    );
}

#[test]
fn interface_as_the_workflow_is_refused_by_the_run_engine() {
    assert_eq!(
        kind_refusal("App\\Kinds\\TimerContract", "run"),
        Some(
            "The class App\\Kinds\\TimerContract is an interface. Give a concrete class that implements it. Concrete classes: App\\Kinds\\ContractWorkflow."
                .into()
        )
    );
}

#[test]
fn abstract_class_as_the_workflow_is_refused() {
    assert_eq!(
        kind_refusal("App\\Kinds\\AbstractWorkflow", "model"),
        Some("The class App\\Kinds\\AbstractWorkflow is abstract. Give a concrete class that extends it.".into())
    );
}

#[test]
fn enum_as_the_workflow_is_refused() {
    assert_eq!(
        kind_refusal("App\\Kinds\\EnumWorkflow", "model"),
        Some("The class App\\Kinds\\EnumWorkflow is an enum. Give a concrete class that has the attribute #[WorkflowInterface].".into())
    );
}

#[test]
fn trait_as_the_workflow_is_refused() {
    assert_eq!(
        kind_refusal("App\\Kinds\\TraitWorkflow", "model"),
        Some("The class App\\Kinds\\TraitWorkflow is a trait. Give a concrete class that uses it.".into())
    );
}

#[test]
fn two_workflow_methods_are_refused() {
    assert_eq!(
        kind_refusal("App\\Kinds\\TwoMethodsWorkflow", "model"),
        Some(
            "The class App\\Kinds\\TwoMethodsWorkflow has #[WorkflowMethod] on 2 methods: run, other. The SDK accepts one workflow method in a class. Keep #[WorkflowMethod] on one method."
                .into()
        )
    );
}

#[test]
fn static_workflow_method_is_refused() {
    assert_eq!(
        kind_refusal("App\\Kinds\\StaticMethodWorkflow", "model"),
        Some("The SDK cannot start the class App\\Kinds\\StaticMethodWorkflow, because the workflow method run is static. Make run a public method that is not static.".into())
    );
}

#[test]
fn protected_workflow_method_is_refused() {
    assert_eq!(
        kind_refusal("App\\Kinds\\ProtectedMethodWorkflow", "model"),
        Some(
            "The SDK cannot start the class App\\Kinds\\ProtectedMethodWorkflow, because the workflow method run is not public. Make run a public method that is not static."
                .into()
        )
    );
}

#[test]
fn static_workflow_method_beside_a_public_one_is_skipped() {
    let outcomes = checked("App\\Kinds\\StaticAndPublicWorkflow", &result_rule(json!(1)), "model").unwrap();

    assert_eq!(verdicts(&outcomes), [("Correct", Verdict::Holds, true, None)]);
}

#[test]
fn class_that_the_autoloader_does_not_find_is_named() {
    let directory = twa::temp_directory("autoload").unwrap();
    std::fs::create_dir_all(directory.join("src")).unwrap();
    std::fs::write(directory.join("composer.json"), r#"{"autoload": {"psr-4": {"Elsewhere\\": "src"}}}"#).unwrap();
    std::fs::write(
        directory.join("src/LostWorkflow.php"),
        "<?php\n\nnamespace Elsewhere;\n\nuse Temporal\\Workflow\\WorkflowInterface;\nuse Temporal\\Workflow\\WorkflowMethod;\n\n#[WorkflowInterface]\nfinal class LostWorkflow\n{\n    #[WorkflowMethod]\n    public function run()\n    {\n        return 1;\n    }\n}\n",
    )
    .unwrap();
    std::os::unix::fs::symlink(project().join("vendor"), directory.join("vendor")).unwrap();

    let error =
        twa::check(&Project::open(&directory).unwrap(), "Elsewhere\\LostWorkflow", &options(json!({ "engine": "run" })), &directory.join("output")).err();
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!(
        error,
        Some(Error::Project(
            "The autoloader of the project does not find the class Elsewhere\\LostWorkflow. Check the autoload paths in composer.json.".into()
        ))
    );
}
