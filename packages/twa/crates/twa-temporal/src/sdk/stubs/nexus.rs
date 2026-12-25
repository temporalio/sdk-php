use super::{Called, text};
use crate::declared::Interface;
use crate::sdk::nexus::{EXECUTE_NEXUS_OPERATION, takes};
use crate::sdk::options::Options;
use crate::sdk::takes::Take;

pub(super) fn called(interface: &Interface<'_>, name: &str) -> Option<Called> {
    interface.declaring("Temporal\\Nexus\\Attribute\\Service")?;
    let Some((method, operation)) = interface.method(name).zip(interface.attribute(name, "Temporal\\Nexus\\Attribute\\Operation")) else {
        return Called::wrong(&format!(
            "Nexus service \"{}\" has no operation method \"{name}\". Did you forget the #[Operation] attribute on the method?",
            interface.name()
        ));
    };
    let operation = operation.text(0, "name").filter(|operation| !operation.is_empty()).unwrap_or_else(|| name.into());
    let call = [text(&operation), Take::Parameter(1)];

    Called::new(&EXECUTE_NEXUS_OPERATION, takes(call, &Options::of_the_stub(), text(&interface.result(&method))), None)
}
