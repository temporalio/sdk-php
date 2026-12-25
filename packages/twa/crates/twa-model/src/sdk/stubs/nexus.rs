use super::{Called, text};
use crate::declared::{Interface, short_name};
use crate::sdk::internal::SERVICE;
use crate::sdk::nexus::{EXECUTE_NEXUS_OPERATION, takes};
use crate::sdk::options::Options;
use crate::sdk::takes::Take;

pub(super) fn called(interface: &Interface<'_>, name: &str) -> Option<Called> {
    let (_, service) = interface.declaring("Temporal\\Nexus\\Attribute\\Service")?;
    let Some((method, operation)) = interface.method(name).zip(interface.attribute(name, "Temporal\\Nexus\\Attribute\\Operation")) else {
        return Called::wrong(&format!(
            "Nexus service \"{}\" has no operation method \"{name}\". Did you forget the #[Operation] attribute on the method?",
            interface.name()
        ));
    };
    let given = |name: Option<String>| name.filter(|name| !name.is_empty());
    let operation = given(operation.text(0, "name")).unwrap_or_else(|| name.into());
    let service = given(service.text(0, "name")).unwrap_or_else(|| short_name(interface.name()).into());
    let service = Take::Row(SERVICE, vec![Take::Field(0, vec!["options", "service"]), text(&service)]);
    let call = [text(&operation), Take::Parameter(1)];

    Called::new(&EXECUTE_NEXUS_OPERATION, takes(call, service, &Options::of_the_stub(), false, text(&interface.result(&method))), None)
}
