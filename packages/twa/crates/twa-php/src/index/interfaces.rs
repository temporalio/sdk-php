use super::class::Class;
use super::missing::Missing;
use super::world::World;
use crate::declaration::{ClassDeclaration, ClassKind};
use std::rc::Rc;
use twa_ir::graph::Name;

pub const TEXT_METHOD: &str = "__tostring";
const TEXT_INTERFACE: &str = "Stringable";

pub fn names(world: &dyn World, declaration: &ClassDeclaration) -> Vec<Name> {
    let mut names = declaration.interfaces.clone();
    let has_text = declaration.methods.iter().any(|id| world.routine(*id).routine.name.eq_ignore_ascii_case(TEXT_METHOD));
    if has_text && declaration.kind != ClassKind::Trait && !declaration.name.eq_ignore_ascii_case(TEXT_INTERFACE) {
        names.push(TEXT_INTERFACE.into());
    }
    if declaration.kind == ClassKind::Enum {
        names.push("UnitEnum".into());
        names.extend(declaration.backing.as_ref().map(|_| "BackedEnum".into()));
    }

    names
}

pub fn add_text(world: &dyn World, class: &mut Class) -> Result<(), Missing> {
    let is_known = class.interfaces.iter().any(|interface| interface.is_named(TEXT_INTERFACE));
    if class.declaration.kind != ClassKind::Trait && class.methods.contains_key(TEXT_METHOD) && !is_known && !class.is_named(TEXT_INTERFACE) {
        class.interfaces.push(world.class(TEXT_INTERFACE)?);
    }

    Ok(())
}

pub fn all(parent: Option<&Rc<Class>>, direct: &[Rc<Class>]) -> Vec<Rc<Class>> {
    let mut result = parent.map(|parent| parent.interfaces.clone()).unwrap_or_default();
    if direct.is_empty() {
        result.reverse();
    }
    let inherited = direct.iter().flat_map(|interface| interface.interfaces.iter().rev());
    for interface in direct.iter().chain(inherited) {
        if !result.iter().any(|known| Rc::ptr_eq(known, interface)) {
            result.push(interface.clone());
        }
    }

    result
}
