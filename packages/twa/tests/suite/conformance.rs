use crate::support::everystate::Specification;
use crate::support::trace::record;
use crate::support::{options, project, replay};
use serde_json::{Value, json};
use std::panic::{AssertUnwindSafe, catch_unwind};
use twa::{Model, ModelOptions, Project};

const CONFORMS: i32 = 0;
const DIFFERS: i32 = 20;
const CLASS: &str = "App\\TripBookingWorkflow";

fn trip_options() -> ModelOptions {
    options(json!({
        "arguments": ["Anna"],
        "failures": { "bookHotel": ["full"], "bookFlight": ["full"], "cancelCar": ["busy"] },
    }))
}

fn trip_model() -> Model {
    Model::convert(&Project::open(&project()).unwrap(), CLASS, &trip_options()).unwrap()
}

fn activity_failure(message: &str) -> Value {
    let cause = json!({ "class": "ApplicationFailure", "message": message, "previous": null });

    json!({ "class": "ActivityFailure", "message": "", "previous": cause })
}

fn trip() -> Vec<Value> {
    record(
        CLASS,
        &trip_options().arguments,
        &[
            json!([{ "event": "start" }]),
            json!([{ "event": "reply", "id": 1, "ok": true, "value": ["reserveCar"] }]),
            json!([{ "event": "reply", "id": 2, "ok": true, "value": { "2": "bookHotel" } }]),
            json!([{ "event": "reply", "id": 3, "ok": false, "error": { "3": activity_failure("full") } }]),
            json!([{ "event": "reply", "id": 5, "ok": true, "value": { "5": null } }]),
            json!([{ "event": "reply", "id": 4, "ok": true, "value": { "4": null } }]),
        ],
    )
}

fn conform(model: &Model, trace: &[Value]) -> i32 {
    Specification::new(model).conform(trace)
}

fn commands(trace: &mut [Value], step: usize) -> &mut Vec<Value> {
    trace[step]["state"]["state"]["commands"][0].as_array_mut().unwrap()
}

#[test]
fn recorded_run_conforms() {
    assert_eq!(conform(&trip_model(), &trip()), CONFORMS);
}

#[test]
fn lost_step_is_rejected() {
    let mut trace = trip();
    trace.remove(4);

    assert_eq!(conform(&trip_model(), &trace), DIFFERS);
}

#[test]
fn lost_command_is_rejected() {
    let mut trace = trip();
    commands(&mut trace, 4).pop();

    assert_eq!(conform(&trip_model(), &trace), DIFFERS);
}

#[test]
fn reordered_commands_are_rejected() {
    let mut trace = trip();
    commands(&mut trace, 4).reverse();

    assert_eq!(conform(&trip_model(), &trace), DIFFERS);
}

#[test]
fn changed_argument_is_rejected() {
    let mut trace = trip();
    commands(&mut trace, 1)[0]["args"][0] = json!("Boris");

    assert_eq!(conform(&trip_model(), &trace), DIFFERS);
}

#[test]
fn changed_outcome_is_rejected() {
    let mut trace = trip();
    commands(&mut trace, 6)[0]["failure"]["previous"]["message"] = json!("busy");

    assert_eq!(conform(&trip_model(), &trace), DIFFERS);
}

#[test]
fn wrong_model_fails_the_replay() {
    let mut model = trip_model();
    model.module = model.module.replace("cancelHotel", "cancelFlight");
    let graph = Specification::new(&model).graph();

    let outcome = catch_unwind(AssertUnwindSafe(|| replay(&graph.paths(), CLASS, &trip_options().arguments)));

    assert!(outcome.is_err());
}

#[test]
fn text_instead_of_null_is_rejected() {
    let mut trace = trip();
    trace[5]["state"]["batch"][0]["value"]["5"] = json!("Null");

    assert_eq!(conform(&trip_model(), &trace), DIFFERS);
}
