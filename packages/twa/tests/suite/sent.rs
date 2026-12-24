use crate::engines::checked;
use crate::rules::verdicts;
use serde_json::{Value, json};
use twa::Verdict;

const PARENT: &str = "App\\ParentWorkflow";
const UNTYPED: &str = "App\\UntypedParentWorkflow";
const EXTERNAL: &str = "App\\Signal\\ExternalSignalWorkflow";

fn parent(rules: Value) -> Value {
    json!({ "arguments": ["Ann"], "results": { "Child": ["done"] }, "rules": rules })
}

fn sent_rules() -> Value {
    let go = json!({ "sentSignals": { "name": "unblock", "arguments": ["go"] } });
    let to_child = json!({ "sentSignals": { "name": "unblock", "child": "Child" } });
    let to_other_child = json!({ "sentSignals": { "name": "unblock", "child": "Other" } });
    parent(json!({
        "SentOnce": { "when": { "condition": { "status": "completed" }, "then": { "equals": [go, { "value": 1 }] } } },
        "SentToTheChild": { "when": { "condition": { "status": "completed" }, "then": { "equals": [to_child, { "value": 1 }] } } },
        "NotToOtherChild": { "always": { "equals": [to_other_child, { "value": 0 }] } },
        "NoOtherSignal": { "always": { "equals": [{ "sentSignals": "other" }, { "value": 0 }] } }
    }))
}

const SENT_VERDICTS: [(&str, Verdict, bool, Option<&str>); 6] = [
    ("SentOnce", Verdict::Holds, true, None),
    ("SentOnceApplies", Verdict::Holds, true, None),
    ("SentToTheChild", Verdict::Holds, true, None),
    ("SentToTheChildApplies", Verdict::Holds, true, None),
    ("NotToOtherChild", Verdict::Holds, true, None),
    ("NoOtherSignal", Verdict::Holds, true, None),
];

fn never_sent() -> Value {
    parent(json!({ "NeverSent": { "never": { "greater": [{ "sentSignals": "unblock" }, { "value": 0 }] } } }))
}

fn witness(engine: &str, field: &str, target: Value, result: Option<Value>) -> Value {
    let mut signal = json!({ "args": ["go"], "at": ["workflows/ParentWorkflow.php:19"], "command": "SignalExternalWorkflow", "id": 3, "name": "unblock" });
    signal[field] = target;
    let events: Vec<Value> = [json!({ "event": "reply", "id": 2, "ok": true, "value": null })].into_iter().chain(result).collect();
    json!([{
        "rule": "NeverSent",
        "check": "NeverSent",
        "passed": false,
        "verdict": "violated",
        "message": "The rule NeverSent is violated.",
        "values": ["sentSignals(unblock) = 1"],
        "trace": [
            {
                "status": "running",
                "events": [{ "event": "start", "arguments": ["Ann"] }],
                "commands": [
                    { "args": ["Ann"], "at": ["workflows/ParentWorkflow.php:18"], "command": "ExecuteChildWorkflow", "id": 1, "name": "Child", "wait": false },
                    { "child": 1, "command": "GetChildWorkflowExecution", "id": 2 },
                    { "command": "Ack" }
                ]
            },
            { "status": "running", "events": events, "commands": [signal] }
        ],
        "engine": engine
    }])
}

#[test]
fn sent_signal_of_a_child_stub_in_the_model() {
    assert_eq!(verdicts(&checked(PARENT, &sent_rules(), "model").unwrap()), SENT_VERDICTS);
}

#[test]
fn sent_signal_of_a_child_stub_in_the_run_engine() {
    assert_eq!(verdicts(&checked(PARENT, &sent_rules(), "run").unwrap()), SENT_VERDICTS);
}

#[test]
fn sent_signal_of_an_untyped_child_stub() {
    let verdicts = |engine| checked(UNTYPED, &sent_rules(), engine).unwrap().into_iter().map(|outcome| (outcome.check, outcome.verdict)).collect::<Vec<_>>();

    let expected: Vec<(String, Verdict)> = SENT_VERDICTS.iter().map(|(check, verdict, ..)| (check.to_string(), *verdict)).collect();

    assert_eq!((verdicts("model"), verdicts("run")), (expected.clone(), expected));
}

#[test]
fn signal_that_is_not_sent_counts_zero() {
    let settings = parent(json!({ "Zero": { "reachable": { "equals": [{ "sentSignals": "unblock" }, { "value": 0 }] } } }));
    let holds = vec![("Zero", Verdict::Holds, true, None)];

    assert_eq!((verdicts(&checked(PARENT, &settings, "model").unwrap()), verdicts(&checked(PARENT, &settings, "run").unwrap())), (holds.clone(), holds));
}

#[test]
fn violated_sent_signal_rule_of_the_model_has_a_witness() {
    assert_eq!(serde_json::to_value(checked(PARENT, &never_sent(), "model").unwrap()).unwrap(), witness("model", "child", json!(1), None));
}

#[test]
fn violated_sent_signal_rule_of_the_run_engine_has_a_witness() {
    assert_eq!(
        serde_json::to_value(checked(PARENT, &never_sent(), "run").unwrap()).unwrap(),
        witness("run", "workflow", json!("child-1"), Some(json!({ "event": "reply", "id": 1, "ok": true, "value": "done" })))
    );
}

#[test]
fn sent_signal_of_an_external_stub_in_the_run_engine() {
    let wake = json!({ "sentSignals": { "name": "wake", "arguments": ["now"], "workflow": "other" } });
    let to_child = json!({ "sentSignals": { "name": "wake", "child": "Child" } });
    let rules = json!({
        "Wakes": { "when": { "condition": "finished", "then": { "equals": [wake, { "value": 1 }] } } },
        "NotToAChild": { "always": { "equals": [to_child, { "value": 0 }] } }
    });

    assert_eq!(
        verdicts(&checked(EXTERNAL, &json!({ "arguments": ["other"], "rules": rules }), "run").unwrap()),
        [("Wakes", Verdict::Holds, true, None), ("WakesApplies", Verdict::Holds, true, None), ("NotToAChild", Verdict::Holds, true, None)]
    );
}

#[test]
fn sent_signal_of_an_external_stub_in_the_model() {
    let wake = json!({ "sentSignals": { "name": "wake", "arguments": ["now"], "workflow": "other" } });
    let to_child = json!({ "sentSignals": { "name": "wake", "child": "Child" } });
    let rules = json!({
        "Wakes": { "when": { "condition": "finished", "then": { "equals": [wake, { "value": 1 }] } } },
        "NotToAChild": { "always": { "equals": [to_child, { "value": 0 }] } }
    });

    assert_eq!(
        verdicts(&checked(EXTERNAL, &json!({ "arguments": ["other"], "rules": rules }), "model").unwrap()),
        [("Wakes", Verdict::Holds, true, None), ("WakesApplies", Verdict::Holds, true, None), ("NotToAChild", Verdict::Holds, true, None)]
    );
}

#[test]
fn operation_atom_does_not_see_a_sent_signal() {
    let calls = json!({ "Calls": { "reachable": { "equals": [{ "calls": "unblock" }, { "value": 1 }] } } });
    let settings = json!({ "arguments": ["Ann"], "results": { "Child": ["done"], "unblock": [null] }, "rules": calls });
    let (model, run) = (checked(PARENT, &settings, "model").err(), checked(PARENT, &settings, "run").err());

    assert_eq!((model.is_some(), run), (true, model));
}
