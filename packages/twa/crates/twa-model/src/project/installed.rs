use twa_php::declaration::Type;
use twa_php::index::Index;

const ACTIVITY_PROXY: &str = "Temporal\\Internal\\Workflow\\ActivityProxy";
const CHANGED: &str = "The temporal/sdk of the project gives the result of an activity call and not a promise. The tool has the rules of the official temporal/sdk, where the call gives a promise. Install the official temporal/sdk.";

pub fn refused(index: &Index) -> Option<String> {
    let call = index.class(ACTIVITY_PROXY).ok()?.method("__call").ok()??;

    (call.signature.result == Some(Type::Mixed)).then(|| CHANGED.into())
}
