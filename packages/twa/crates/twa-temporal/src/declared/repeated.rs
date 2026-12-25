use super::Interface;
use twa_php::declaration::ClassDeclaration;
use twa_php::index::Index;
use twa_php::index::missing::Missing;

pub(crate) fn may_declare(index: &Index, missing: &Missing, attribute: &str) -> bool {
    let Missing::Repeated { name, places } = missing else { return true };
    let mut units = places.iter().filter_map(|(path, _)| index.file(path).ok());

    units.any(|unit| unit.named(name).into_iter().any(|class| declares(index, class, attribute)))
}

fn declares(index: &Index, class: &ClassDeclaration, attribute: &str) -> bool {
    let mut above = class.parent.iter().chain(&class.interfaces);

    class.attributes.iter().any(|own| own.name.eq_ignore_ascii_case(attribute))
        || above.any(|name| Interface::of(index, name).is_some_and(|interface| interface.declaring(attribute).is_some()))
}
