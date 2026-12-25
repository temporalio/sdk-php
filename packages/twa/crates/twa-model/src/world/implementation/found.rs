use crate::declared::{self, Interface};
use std::rc::Rc;
use twa_ir::graph::Name;
use twa_php::declaration::ClassKind;
use twa_php::index::Index;
use twa_php::index::class::Method;

pub fn found(index: &Index, activity: &str) -> Vec<(Name, Rc<Method>)> {
    let mut found = vec![];
    for name in index.project_classes() {
        let Some(class) = index.class(&name).ok().filter(|class| class.declaration.kind == ClassKind::Class && !class.declaration.flags.is_abstract) else {
            continue;
        };
        let Some(interface) = Interface::of(index, &name) else { continue };
        let named = class.methods.values().filter(|method| declared::activity(&interface, &method.name).is_some_and(|own| own.name == activity));
        found.extend(named.map(|method| (class.name().clone(), method.clone())));
    }

    found
}
