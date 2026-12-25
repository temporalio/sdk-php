use crate::sdk::effects::{answering, is_true};
use crate::sdk::method::Method;
use crate::sdk::operation::{Kind, Operation};
use crate::sdk::options::Options;
use crate::sdk::takes::Take;
use twa_ir::effect::Effect;
use twa_ir::value::Content;

const NAME: usize = 0;
const LOCAL: usize = 2;
const CANCELLATION: usize = 3;
const ID: usize = 4;
const RESULT: usize = 5;
const TIMEOUTS: &[&str] = &["scheduleToCloseTimeout", "startToCloseTimeout", "heartbeatTimeout", "scheduleToStartTimeout"];

pub const EXECUTE_ACTIVITY: Method = Method {
    operation: Some(operation),
    ..Method::command("Temporal\\Workflow::executeActivity", effect)
        .takes(|| {
            let is_local = Take::IsA(2, "Temporal\\Activity\\LocalActivityOptions");

            takes([Take::Parameter(0), Take::Parameter(1)], is_local, &Options::parameter(2), Take::Parameter(3))
        })
        .compares(&[NAME, LOCAL, CANCELLATION, ID])
};

pub(in crate::sdk) fn takes(call: [Take; 2], is_local: Take, options: &Options, result: Take) -> Vec<Take> {
    let own = [
        is_local,
        options.field(&["cancellationType"]),
        options.field(&["activityId"]),
        result,
        options.field(&["retryOptions", "maximumAttempts"]),
        options.field(&["retryOptions", "nonRetryableExceptions"]),
    ];

    call.into_iter().chain(own).chain(options.timeouts(TIMEOUTS)).collect()
}

fn operation(operands: &[Content]) -> Operation {
    let kind = if is_true(operands.get(LOCAL)) { Kind::LocalActivity } else { Kind::Activity };

    Operation::named(kind, &operands[NAME])
}

fn effect(operands: &[Content]) -> Effect {
    let command = if is_true(operands.get(LOCAL)) { "ExecuteLocalActivity" } else { "ExecuteActivity" };

    answering(command, operands.get(RESULT))
}
