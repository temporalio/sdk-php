use crate::engines::checked;
use crate::rules::verdicts;
use serde_json::{Value, json};
use twa::{Error, Verdict};

const COUNTER: &str = "App\\Query\\CounterWorkflow";
const EFFECT: &str = "App\\Query\\EffectWorkflow";

fn counter(rules: Value) -> Value {
    json!({ "signals": { "add": [[]] }, "maxMessages": 2, "rules": rules })
}

fn counter_rules() -> Value {
    counter(json!({
        "CountAtTheEnd": { "when": { "condition": { "status": "completed" }, "then": { "equals": [{ "query": "count" }, { "value": 2 }] } } },
        "PlusTen": { "reachable": { "equals": [{ "query": { "name": "plus", "arguments": [10] } }, { "value": 11 }] } },
        "NoValueAtTheStart": { "never": { "and": [{ "status": "new" }, { "equals": [{ "query": "count" }, { "value": 0 }] }] } }
    }))
}

const COUNTER_VERDICTS: [(&str, Verdict, bool, Option<&str>); 4] = [
    ("CountAtTheEnd", Verdict::Holds, true, None),
    ("CountAtTheEndApplies", Verdict::Holds, true, None),
    ("PlusTen", Verdict::Holds, true, None),
    ("NoValueAtTheStart", Verdict::Holds, true, None),
];

fn never_two() -> Value {
    counter(json!({ "NeverTwo": { "never": { "equals": [{ "query": "count" }, { "value": 2 }] } } }))
}

fn refusal(query: &str) -> Option<Error> {
    let rules = json!({ "Read": { "reachable": { "equals": [{ "query": query }, { "value": 0 }] } } });

    checked(EFFECT, &json!({ "rules": rules }), "model").err()
}

fn effect(query: &str, line: u32) -> Option<Error> {
    Some(Error::Unsupported {
        reason: format!("The query {query} has an effect, for example a command, a yield or a write to a property"),
        file: "EffectWorkflow.php".into(),
        line,
        action: "To check this code, give the option \"engine\": \"run\".".into(),
    })
}

fn witness(engine: &str) -> Value {
    let signal = json!({ "event": "signal", "message": { "add": [] } });
    json!([{
        "rule": "NeverTwo",
        "check": "NeverTwo",
        "passed": false,
        "verdict": "violated",
        "message": "The rule NeverTwo is violated.",
        "values": ["query(count) = 2"],
        "trace": [
            { "status": "running", "events": [{ "event": "start" }], "commands": [{ "command": "Ack" }] },
            { "status": "running", "events": [signal], "commands": [{ "command": "Ack" }] },
            {
                "status": "completed",
                "events": [signal],
                "commands": [
                    { "command": "Ack" },
                    { "at": ["workflows/Query/CounterWorkflow.php:23"], "command": "CompleteWorkflow", "id": 1, "result": 2 }
                ]
            }
        ],
        "engine": engine
    }])
}

#[test]
fn query_result_in_the_model() {
    assert_eq!(verdicts(&checked(COUNTER, &counter_rules(), "model").unwrap()), COUNTER_VERDICTS);
}

#[test]
fn query_result_in_the_run_engine() {
    assert_eq!(verdicts(&checked(COUNTER, &counter_rules(), "run").unwrap()), COUNTER_VERDICTS);
}

#[test]
fn query_has_no_value_in_a_stuck_run() {
    let settings = json!({ "rules": { "Count": { "reachable": { "equals": [{ "query": "count" }, { "value": 1 }] } } } });
    for engine in ["model", "run"] {
        let outcomes = checked("App\\Query\\StuckWorkflow", &settings, engine).unwrap();
        assert_eq!(verdicts(&outcomes), [("Count", Verdict::Violated, false, Some("The state of the rule Count is not reachable."))], "{engine}");
    }
}

#[test]
fn violated_query_rule_of_the_model_has_a_witness() {
    let outcomes = checked(COUNTER, &never_two(), "model").unwrap();

    assert_eq!(serde_json::to_value(&outcomes).unwrap(), witness("model"));
}

#[test]
fn violated_query_rule_of_the_run_engine_has_a_witness() {
    let outcomes = checked(COUNTER, &never_two(), "run").unwrap();

    assert_eq!(serde_json::to_value(&outcomes).unwrap(), witness("run"));
}

#[test]
fn query_with_an_unknown_value_stops_only_the_model() {
    let settings = json!({ "rules": { "Stamp": { "never": { "equals": [{ "query": "stamp" }, { "value": 2000 }] } } } });
    let stamp = "App\\Query\\StampWorkflow";

    assert_eq!(
        (verdicts(&checked(stamp, &settings, "model").unwrap()), verdicts(&checked(stamp, &settings, "run").unwrap())),
        (
            vec![(
                "Stamp",
                Verdict::Error,
                false,
                Some(
                    "The rule Stamp compares a value that the model does not know: {\"query\":\"stamp\"}. To check this rule, give the option \"engine\": \"run\"."
                )
            )],
            vec![("Stamp", Verdict::Holds, true, None)]
        )
    );
}

#[test]
fn unknown_query() {
    let settings = counter(json!({ "Absent": { "reachable": { "equals": [{ "query": "absent" }, { "value": 0 }] } } }));
    let error = Some(Error::Project("The workflow has no query absent.".into()));

    assert_eq!((checked(COUNTER, &settings, "model").err(), checked(COUNTER, &settings, "run").err()), (error.clone(), error));
}

#[test]
fn query_that_sends_a_command() {
    assert_eq!(refusal("command"), effect("command", 30));
}

#[test]
fn query_that_yields() {
    assert_eq!(refusal("yields"), effect("yields", 38));
}

#[test]
fn query_that_writes_a_property() {
    assert_eq!(refusal("writes"), effect("writes", 46));
}

#[test]
fn object_argument_of_a_query() {
    let rules = json!({ "Owner": { "reachable": { "equals": [{ "query": { "name": "basket", "arguments": [{ "owner": "Ann", "items": [] }] } }, { "value": "Ann" }] } } });

    let error = Error::Unsupported {
        reason: "Unsupported object argument of a query".into(),
        file: "EffectWorkflow.php".into(),
        line: 52,
        action: "To check this code, give the option \"engine\": \"run\".".into(),
    };

    assert_eq!(checked(EFFECT, &json!({ "rules": rules }), "model").err(), Some(error));
}

#[test]
fn query_result_adds_no_distinct_state() {
    let distinct = |rules: Value| crate::support::specification(COUNTER, &crate::support::options(counter(rules))).check()["distinct"].clone();

    let without = distinct(json!({ "Ends": { "eventually": "finished" } }));
    let with = distinct(json!({ "Two": { "reachable": { "equals": [{ "query": "count" }, { "value": 2 }] } } }));

    assert_eq!((without, with), (json!(4), json!(4)));
}
