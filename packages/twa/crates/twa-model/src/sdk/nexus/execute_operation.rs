use crate::sdk::effects::{answering, named};
use crate::sdk::given::{Given, Test};
use crate::sdk::internal::NEXUS_CANCELLATION;
use crate::sdk::limits::limits;
use crate::sdk::method::{Form, Method};
use crate::sdk::operation::{Kind, Limits, Operation, texts};
use crate::sdk::options::Options;
use crate::sdk::takes::Take;
use twa_ir::effect::Effect;
use twa_ir::graph::Constant;
use twa_ir::value::Content;

const NAME: usize = 0;
const ENDPOINT: usize = 2;
const SERVICE: usize = 3;
const CANCELLATION: usize = 4;
const HANDLE: usize = 5;
const TYPE: usize = 6;
pub(super) const TIMEOUTS: usize = 7;
const ABSENT: usize = usize::MAX;
const NO_ENDPOINT: &str = "has no endpoint set. Call NexusOperationOptions::withEndpoint('your-endpoint') before passing options to newNexusServiceStub() or newUntypedNexusServiceStub().";
const NO_SERVICE: &str =
    "\"Nexus service is empty; call NexusOperationOptions::withService() or pass a #[Service]-annotated interface to newNexusServiceStub()\"";
const NO_NAME: &str = "\"Nexus operation name must be a non-empty string\"";

pub const EXECUTE_NEXUS_OPERATION: Method = Method {
    operation: Some(operation),
    compared: Some(&[NAME, SERVICE, CANCELLATION]),
    ..Method::new("Temporal\\Workflow::executeNexusOperation", effect, Form::Command(form))
        .takes(|| takes([Take::Parameter(0), Take::Parameter(1)], Take::Field(2, vec!["service"]), &Options::parameter(2), false, Take::Parameter(3)))
};

pub(in crate::sdk) fn takes(call: [Take; 2], service: Take, options: &Options, gives_handle: bool, result: Take) -> Vec<Take> {
    let cancellation = Take::Row(NEXUS_CANCELLATION, vec![options.field(&["cancellationType", "name"])]);

    let own = [options.field(&["endpoint"]), service, cancellation, Take::Constant(Constant::Bool(gives_handle)), result];

    call.into_iter().chain(own).chain(options.timeouts(Kind::Nexus.timeouts())).collect()
}

pub(super) fn operation(operands: &[Content]) -> Operation {
    Operation {
        kind: Kind::Nexus,
        names: texts(&operands[0]),
        result: named(operands.get(TYPE)),
        limits: Limits::of(Kind::Nexus, &operands[TIMEOUTS..], None, None),
    }
}

fn effect(operands: &[Content]) -> Effect {
    answering("ExecuteNexusOperation", operands.get(TYPE))
}

fn form(given: &Given) -> String {
    let refused = |message: &str| given.misuse("\"InvalidArgumentException\"", message);
    let inputs = || Test::Asked(format!("Len({}) > 1", given.payloads(1))).choose(|| refused(&too_many_inputs(given)), || started(given));
    let named = || given.is(NAME, "\"\"").choose(|| refused(NO_NAME), inputs);
    let served = || is_empty(given, SERVICE).choose(|| refused(NO_SERVICE), named);

    is_empty(given, ENDPOINT).choose(|| refused(&no_endpoint(given)), served)
}

fn is_empty(given: &Given, position: usize) -> Test {
    given.is(position, "Null").or(given.is(position, "\"\""))
}

fn no_endpoint(given: &Given) -> String {
    let named = || format!("(\"Nexus stub for service '\" \\o {} \\o \"' {NO_ENDPOINT}\")", given.operand(SERVICE));

    is_empty(given, SERVICE).choose(|| format!("\"Nexus stub for this operation {NO_ENDPOINT}\""), named)
}

fn too_many_inputs(given: &Given) -> String {
    format!("\"A Nexus operation accepts at most one input, \" \\o ToString(Len({})) \\o \" given.\"", given.payloads(1))
}

fn started(given: &Given) -> String {
    let [name, _, endpoint, service, cancellation, ..] = given.operands else { unreachable!("the operands of a Nexus operation") };

    format!(
        "[call |-> \"nexus\", name |-> {name}, args |-> {}, endpoint |-> {endpoint}, service |-> {service}, cancellation |-> {cancellation}, handle |-> {}, limits |-> {}]",
        given.payloads(1),
        given.is(HANDLE, "TRUE").text(),
        limits(given, Kind::Nexus, TIMEOUTS, ABSENT, ABSENT),
    )
}
