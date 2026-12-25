use crate::sdk;
use twa_ir::graph::{Name, Operand};
use twa_php::bind::{Request, Steps};
use twa_php::declaration::Type;
use twa_php::index::class::{Class, Method};

const CLIENTS: [&str; 10] = [
    "Temporal\\Client\\Activity\\ActivityHandle",
    "Temporal\\Client\\ActivityClientInterface",
    "Temporal\\Client\\ActivityCompletionClientInterface",
    "Temporal\\Client\\GRPC\\GrpcClientInterface",
    "Temporal\\Client\\Schedule\\ScheduleHandle",
    "Temporal\\Client\\ScheduleClientInterface",
    "Temporal\\Client\\Update\\UpdateHandle",
    "Temporal\\Client\\WorkflowClientInterface",
    "Temporal\\Workflow\\WorkflowRunInterface",
    STUB,
];
const STUB: &str = "Temporal\\Internal\\Client\\WorkflowProxy";
const CONSTRUCTOR: &str = "__construct";

pub(crate) fn owner(class: &Class) -> Option<&Class> {
    let parents = std::iter::successors(class.parent.as_deref(), |class| class.parent.as_deref());
    let mut owners = std::iter::once(class).chain(parents).chain(class.interfaces.iter().map(|interface| &**interface));

    owners.find(|owner| CLIENTS.contains(&&**owner.name()))
}

pub(crate) fn call(request: &Request<'_>, class: &Class, steps: &mut Steps<'_>) -> Operand {
    let construct = if **class.name() == *STUB { Operand::NULL } else { Operand::text(format!("{}::{}", class.name(), request.name)) };
    let result = result(class, request.name, request.method).map_or(Operand::NULL, |class| Operand::text(&*class));
    let given = request.receiver.iter().chain(&request.arguments).chain(request.named.iter().map(|(_, value)| value)).cloned();

    steps.compute(sdk::row(sdk::CLIENT_CALL).expect("the row of a call of a client"), [construct, result].into_iter().chain(given).collect())
}

fn result(class: &Class, name: &str, method: Option<&Method>) -> Option<Name> {
    if name == CONSTRUCTOR {
        return Some(class.name().clone());
    }
    let method = method?;
    match method.scope.hint(method.signature.result.as_ref()?) {
        Type::Class(name) => Some(name),
        Type::Late => Some(class.name().clone()),
        Type::Object => Some(STUB.into()),
        _ => None,
    }
}
