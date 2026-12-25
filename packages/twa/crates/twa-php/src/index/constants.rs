use super::class::{Class, ClassConstant};
use crate::declaration::Visibility;
use std::rc::Rc;

pub fn link(class: &mut Class) {
    for constant in &class.declaration.constants {
        let own = ClassConstant {
            name: constant.name.clone(),
            flags: constant.flags,
            hint: constant.hint.clone(),
            value: constant.value,
            is_case: constant.is_case,
            attributes: constant.attributes.clone(),
            scope: class.scope.clone(),
            declared_in: class.name().clone(),
        };
        class.constants.insert(constant.name.clone(), Rc::new(own));
    }
    inherit(class, &class.parent.iter().cloned().collect::<Vec<_>>());
    for constant in class.traits.iter().flat_map(|used| used.constants.values()) {
        let copy = || {
            Rc::new(ClassConstant {
                name: constant.name.clone(),
                flags: constant.flags,
                hint: constant.hint.clone(),
                value: constant.value,
                is_case: constant.is_case,
                attributes: constant.attributes.clone(),
                scope: class.scope.clone(),
                declared_in: constant.declared_in.clone(),
            })
        };
        class.constants.entry(constant.name.clone()).or_insert_with(copy);
    }
    inherit(class, &class.interfaces.clone());
}

fn inherit(class: &mut Class, parents: &[Rc<Class>]) {
    for constant in parents.iter().flat_map(|parent| parent.constants.values()) {
        if constant.flags.visibility != Visibility::Private {
            class.constants.entry(constant.name.clone()).or_insert_with(|| constant.clone());
        }
    }
}
