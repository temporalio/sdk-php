use crate::engines::checked;
use crate::support::trace::record;
use crate::support::{options, replay, specification};
use serde_json::{Map, Value, json};
use twa::Verdict;

fn possible(class: &str, settings: &Value, engine: &str, results: &[&str]) -> Vec<String> {
    let never = |result: &&str| (result.to_string(), json!({ "never": { "equals": [{ "result": [] }, { "value": result }] } }));
    let mut settings = settings.clone();
    settings["rules"] = Value::Object(results.iter().map(never).collect::<Map<_, _>>());

    checked(class, &settings, engine).unwrap().into_iter().filter(|outcome| outcome.verdict == Verdict::Violated).map(|outcome| outcome.check).collect()
}

fn check(name: &str, settings: Value, results: &[&str], model: &[&str], run: &[&str]) {
    let class = format!("App\\Timers\\{name}Workflow");
    let world = options(settings.clone());
    replay(&specification(&class, &world).graph().paths(), &class, &world.arguments);

    assert_eq!(possible(&class, &settings, "model", results), model);
    assert_eq!(possible(&class, &settings, "run", results), run);
}

fn same_task(a: u64, b: u64, batch: usize, expected: &[&str]) {
    check("SameTask", json!({ "arguments": [a, b], "batchSize": batch }), &["a", "b"], expected, expected);
}

fn later_task(a: u64, b: u64, expected: &[&str]) {
    check("LaterTask", json!({ "arguments": [a, b] }), &["a", "b"], expected, expected);
}

#[test]
fn short_then_long() {
    same_task(5, 10, 1, &["a"]);
}

#[test]
fn long_then_short() {
    same_task(10, 5, 1, &["b"]);
}

#[test]
fn long_then_short_in_one_batch() {
    same_task(10, 5, 2, &["b"]);
}

#[test]
fn equal_timers() {
    same_task(5, 5, 1, &["a"]);
}

#[test]
fn longer_by_one_second() {
    same_task(6, 5, 1, &["b"]);
}

#[test]
fn longer_by_less_than_one_second() {
    check("NearlyEqual", json!({}), &["a", "b"], &["a", "b"], &["a", "b"]);
}

#[test]
fn equal_timer_in_a_later_task() {
    later_task(10, 10, &["a"]);
}

#[test]
fn short_timer_in_a_later_task() {
    later_task(10, 5, &["a", "b"]);
}

#[test]
fn unknown_length() {
    check("UnknownLength", json!({}), &["a", "b"], &["a", "b"], &["a"]);
}

#[test]
fn timer_with_a_null_length() {
    for (seconds, distinct) in [(json!(null), 2), (json!(5), 4)] {
        crate::promises::check("App\\Timers\\OptionalLengthWorkflow", json!({ "arguments": [seconds] }), distinct, 1, &[]);
    }
}

#[test]
fn timer_before_the_timeout() {
    check("Timeout", json!({ "arguments": [5, 10] }), &["ready", "late"], &["ready"], &["ready"]);
}

#[test]
fn timer_after_the_timeout() {
    check("Timeout", json!({ "arguments": [10, 5] }), &["ready", "late"], &["late"], &["late"]);
}

const ORDERS: [&str; 5] = ["WorkLong", "ShortWorkLong", "ShortLongWork", "LongShortWork", "LongWork"];

#[test]
fn cancelled_timer_beside_an_activity() {
    check("CancelledTimer", json!({}), &ORDERS, &ORDERS[..3], &ORDERS[..3]);
}

#[test]
fn lost_attempt_beside_timers() {
    let orders = |engine: &str| possible("App\\Timers\\CancelledTimerWorkflow", &json!({ "lostAttempts": 1 }), engine, &ORDERS);

    assert_eq!(orders("model"), ORDERS[..3]);
    assert_eq!(orders("run"), ORDERS[..3]);
}

fn conform(ids: [u64; 2]) -> i32 {
    let class = "App\\Timers\\SameTaskWorkflow";
    let world = options(json!({ "arguments": [10, 5] }));
    let fired = ids.map(|id| json!([{ "event": "reply", "id": id, "ok": true, "value": [[]] }]));
    let batches = [json!([{ "event": "start" }]), fired[0].clone(), fired[1].clone()];

    specification(class, &world).conform(&record(class, &world.arguments, &batches))
}

#[test]
fn trace_with_the_short_timer_first_conforms() {
    assert_eq!(conform([2, 1]), 0);
}

#[test]
fn trace_with_the_long_timer_first_differs() {
    assert_eq!(conform([1, 2]), 20);
}
