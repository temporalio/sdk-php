use crate::sdk::effects::{answering, is_true, named};
use crate::sdk::failure::refused_cancellation;
use crate::sdk::given::Given;
use crate::sdk::limits::limits;
use crate::sdk::method::{Form, Method};
use crate::sdk::operation::{Kind, Limits, Operation, texts};
use crate::sdk::options::Options;
use crate::sdk::takes::Take;
use twa_ir::effect::Effect;
use twa_ir::graph::Constant;
use twa_ir::value::Content;

const STUB: usize = 2;
const RESULT: usize = 3;
const AGAIN: usize = 4;
const CANCELLATION: usize = 5;
const CLOSE_POLICY: usize = 6;
const ID: usize = 7;
const TYPE: usize = 8;
const ATTEMPTS: usize = 9;
const EXCEPTIONS: usize = 10;
const TIMEOUTS: usize = 11;
const WAIT_REQUESTED: &str = "1";
const ABANDON: &str = "3";
const ABANDONED: &str = "2";

pub const EXECUTE_CHILD_WORKFLOW: Method = Method {
    operation: Some(operation),
    compared: Some(&[0, CANCELLATION, ID]),
    ..Method::new("Temporal\\Workflow::executeChildWorkflow", effect, Form::Command(form)).takes(|| {
        let started = [Take::Constant(Constant::Null), Take::Constant(Constant::Bool(true)), Take::Constant(Constant::Null)];

        takes([Take::Parameter(0), Take::Parameter(1)], started, &Options::parameter(2), Take::Parameter(3))
    })
};

pub(in crate::sdk) fn takes(call: [Take; 2], started: [Take; 3], options: &Options, result: Take) -> Vec<Take> {
    let own = [
        options.field(&["cancellationType"]),
        options.field(&["parentClosePolicy"]),
        options.field(&["workflowId"]),
        result,
        options.field(&["retryOptions", "maximumAttempts"]),
        options.field(&["retryOptions", "nonRetryableExceptions"]),
    ];

    call.into_iter().chain(started).chain(own).chain(options.timeouts(Kind::ChildWorkflow.timeouts())).collect()
}

fn operation(operands: &[Content]) -> Operation {
    let is_awaited = is_true(operands.get(RESULT));

    Operation {
        kind: Kind::ChildWorkflow,
        names: texts(&operands[0]),
        result: named(operands.get(TYPE)).filter(|_| is_awaited),
        limits: Limits::of(Kind::ChildWorkflow, &operands[TIMEOUTS..], operands.get(ATTEMPTS), operands.get(EXCEPTIONS)),
    }
}

fn effect(operands: &[Content]) -> Effect {
    answering("ExecuteChildWorkflow", operands.get(TYPE))
}

fn form(given: &Given) -> String {
    let refused = |cancellation| refused_cancellation("Temporal\\Workflow\\ChildWorkflowOptions", cancellation);
    let requested = || given.is(CANCELLATION, WAIT_REQUESTED).choose(|| refused(WAIT_REQUESTED), || child(given));

    given.is(CANCELLATION, ABANDON).choose(|| refused(ABANDON), requested)
}

fn child(given: &Given) -> String {
    let stub = given.is(STUB, "Null").choose(|| "0".into(), || format!("{}.object", given.operand(STUB)));
    let mut child = format!(
        "[call |-> \"child\", name |-> {}, args |-> {}, wait |-> {}, stub |-> {stub}, result |-> {}, limits |-> {}]",
        given.operand(0),
        given.payloads(1),
        given.is(CANCELLATION, "0").text(),
        given.operand(RESULT),
        limits(given, Kind::ChildWorkflow, TIMEOUTS, ATTEMPTS, EXCEPTIONS),
    );
    let fields = [
        (given.is(AGAIN, "Null"), format!("[again |-> {}]", given.operand(AGAIN))),
        (given.is(CLOSE_POLICY, ABANDONED).not(), "[abandoned |-> TRUE]".into()),
        (given.is(ID, "Null"), format!("[workflowId |-> {}]", given.operand(ID))),
    ];
    for (is_absent, field) in fields {
        child = is_absent.choose(|| child.clone(), || format!("({field} @@ {child})"));
    }

    child
}
