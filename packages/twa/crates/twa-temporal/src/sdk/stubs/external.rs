use super::workflow::signal;
use super::{Called, text};
use crate::declared::Interface;
use crate::sdk::external::SIGNAL;
use crate::sdk::takes::Take;

pub(super) fn called(interface: &Interface<'_>, name: &str) -> Option<Called> {
    let Some((signal, method)) = signal(interface, name) else {
        return Called::wrong(&format!(
            "External workflows only support signal methods, however the called method named \"{name}\" of external workflow \"{}\" is not valid signal method.",
            interface.name()
        ));
    };

    Called::new(&SIGNAL, vec![Take::Field(0, vec!["execution", "id"]), text(&signal), Take::Parameter(1)], Some(method))
}
