use super::{Called, text};
use crate::declared::{Interface, activity};
use crate::sdk::activity::{EXECUTE_ACTIVITY, takes};
use crate::sdk::options::Options;
use crate::sdk::takes::Take;
use twa_ir::graph::Constant;

pub(super) fn called(interface: &Interface<'_>, name: &str) -> Option<Called> {
    let Some((activity, method)) = activity(interface, name).zip(interface.method(name)) else {
        return Called::wrong(&format!("The given stub class \"{}\" does not contain an activity method named \"{name}\"", interface.name()));
    };
    let retry = interface.attribute(name, "Temporal\\Common\\MethodRetry").and_then(|retry| retry.number(2, "maximumAttempts"));
    let is_local = Take::Constant(Constant::Bool(activity.is_local));
    let takes = takes([text(&activity.name), Take::Parameter(1)], is_local, &Options::of_the_stub(), retry, text(&interface.result(&method)));

    Called::new(&EXECUTE_ACTIVITY, takes, Some(method))
}
