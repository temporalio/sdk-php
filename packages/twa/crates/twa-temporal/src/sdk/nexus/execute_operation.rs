use crate::sdk::effects::answering;
use crate::sdk::method::Method;
use crate::sdk::operation::{Kind, Operation};
use crate::sdk::options::Options;
use crate::sdk::takes::Take;

const NAME: usize = 0;
const SERVICE: usize = 2;
const CANCELLATION: usize = 3;
const RESULT: usize = 4;
const TIMEOUTS: &[&str] = &["scheduleToCloseTimeout", "scheduleToStartTimeout", "startToCloseTimeout"];

pub const EXECUTE_NEXUS_OPERATION: Method = Method {
    operation: Some(|operands| Operation::named(Kind::Nexus, &operands[NAME])),
    ..Method::command("Temporal\\Workflow::executeNexusOperation", |operands| answering("ExecuteNexusOperation", operands.get(RESULT)))
        .takes(|| takes([Take::Parameter(0), Take::Parameter(1)], &Options::parameter(2), Take::Parameter(3)))
        .compares(&[NAME, SERVICE, CANCELLATION])
};

pub(in crate::sdk) fn takes(call: [Take; 2], options: &Options, result: Take) -> Vec<Take> {
    let own = [options.field(&["service"]), options.field(&["cancellationType", "name"]), result, options.field(&["endpoint"])];

    call.into_iter().chain(own).chain(options.timeouts(TIMEOUTS)).collect()
}
