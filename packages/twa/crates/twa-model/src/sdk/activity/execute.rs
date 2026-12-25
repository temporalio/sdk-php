use crate::sdk::effects::{answering, is_true, named};
use crate::sdk::failure::refused_cancellation;
use crate::sdk::given::Given;
use crate::sdk::internal::{ATTEMPTS, NO_LIMIT, WAITS};
use crate::sdk::limits::limits;
use crate::sdk::method::{Form, Method};
use crate::sdk::operation::{Kind, Limits, Operation, texts};
use crate::sdk::options::Options;
use crate::sdk::takes::Take;
use twa_ir::effect::Effect;
use twa_ir::graph::Constant;
use twa_ir::value::Content;

const WAIT: usize = 2;
const LIMIT: usize = 3;
const LOCAL: usize = 5;
const CANCELLATION: usize = 6;
const TYPE: usize = 7;
const ID: usize = 8;
const EXCEPTIONS: usize = 9;
const TIMEOUTS: usize = 10;
const ABANDON: &str = "2";

pub const EXECUTE_ACTIVITY: Method = Method {
    operation: Some(operation),
    compared: Some(&[0, WAIT, LOCAL, CANCELLATION, ID]),
    ..Method::new("Temporal\\Workflow::executeActivity", effect, Form::Command(form)).takes(|| {
        let is_local = Take::IsA(2, "Temporal\\Activity\\LocalActivityOptions");

        takes([Take::Parameter(0), Take::Parameter(1)], is_local, &Options::parameter(2), None, Take::Parameter(3))
    })
};

pub(in crate::sdk) fn takes(call: [Take; 2], is_local: Take, options: &Options, retry: Option<i64>, result: Take) -> Vec<Take> {
    let attempts = vec![options.field(&["retryOptions", "maximumAttempts"]), Take::Constant(retry.map_or(Constant::Null, Constant::Int))];
    let cancellation = options.field(&["cancellationType"]);
    let own = [
        Take::Row(WAITS, vec![cancellation.clone()]),
        Take::Row(ATTEMPTS, attempts),
        Take::Row(NO_LIMIT, vec![]),
        is_local,
        cancellation,
        result,
        options.field(&["activityId"]),
        options.field(&["retryOptions", "nonRetryableExceptions"]),
    ];

    call.into_iter().chain(own).chain(options.timeouts(Kind::Activity.timeouts())).collect()
}

fn operation(operands: &[Content]) -> Operation {
    let kind = if is_true(operands.get(LOCAL)) { Kind::LocalActivity } else { Kind::Activity };

    Operation {
        kind,
        names: texts(&operands[0]),
        result: named(operands.get(TYPE)),
        limits: Limits::of(kind, &operands[TIMEOUTS..], operands.get(LIMIT), operands.get(EXCEPTIONS)),
    }
}

fn effect(operands: &[Content]) -> Effect {
    let command = if is_true(operands.get(LOCAL)) { "ExecuteLocalActivity" } else { "ExecuteActivity" };

    answering(command, operands.get(TYPE))
}

fn form(given: &Given) -> String {
    let local = || {
        format!("[call |-> \"localActivity\", name |-> {}, args |-> {}, limits |-> {}]", given.operand(0), given.payloads(1), own(given, Kind::LocalActivity))
    };
    let refused = || refused_cancellation("Temporal\\Activity\\ActivityOptions", ABANDON);

    given.is(LOCAL, "TRUE").choose(local, || given.is(CANCELLATION, ABANDON).choose(refused, || remote(given)))
}

fn own(given: &Given, kind: Kind) -> String {
    limits(given, kind, TIMEOUTS, LIMIT, EXCEPTIONS)
}

fn remote(given: &Given) -> String {
    let [name, _, wait, attempts, limit, ..] = given.operands else { unreachable!("the operands of an activity") };
    let activity = format!(
        "[call |-> \"activity\", name |-> {name}, args |-> {}, wait |-> {wait}, attempts |-> {attempts}, limit |-> {limit}, limits |-> {}]",
        given.payloads(1),
        own(given, Kind::Activity),
    );
    let is_generated = given.is(ID, "Null").or(given.is(ID, "\"\""));

    is_generated.choose(|| activity.clone(), || format!("([activityId |-> {}] @@ {activity})", given.operand(ID)))
}
