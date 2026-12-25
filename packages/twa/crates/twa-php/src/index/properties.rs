use super::class::{Class, Property};
use super::world::World;
use crate::declaration::{ClassKind, Flags, PropertyDeclaration, Type, Visibility};
use std::rc::Rc;
use twa_ir::graph::FunctionId;

pub fn link(world: &dyn World, class: &mut Class) {
    let mut own: Vec<_> = enum_properties(class);
    own.extend(class.declaration.properties.iter().map(|property| own_property(world, class, property)));
    class.properties.extend(own.into_iter().map(|property| (property.name.clone(), Rc::new(property))));
    let parent: Vec<_> = class.parent.iter().cloned().collect();
    agree(world, class, &parent);
    inherit(class, &parent);
    for used in class.traits.iter().flat_map(|used| used.properties.values()) {
        let property = Rc::new(Property { scope: class.scope.clone(), ..(**used).clone() });
        if used.flags.is_static {
            class.properties.insert(property.name.clone(), property);
        } else {
            class.properties.entry(property.name.clone()).or_insert(property);
        }
    }
    let interfaces = class.interfaces.clone();
    agree(world, class, &interfaces);
    inherit(class, &interfaces);
}

fn own_property(world: &dyn World, class: &Class, property: &PropertyDeclaration) -> Property {
    let hook = |kind: &str| property.hooks.iter().copied().find(|id: &FunctionId| world.routine(*id).routine.name.ends_with(kind));
    let mut flags = property.flags;
    flags.is_readonly |= class.declaration.flags.is_readonly;
    flags.is_abstract |= class.declaration.kind == ClassKind::Interface;
    flags.is_final |= flags.write_visibility == Some(Visibility::Private) && flags.visibility != Visibility::Private;

    Property {
        name: property.name.clone(),
        flags,
        hint: property.hint.clone(),
        default: property.default,
        get: hook("::get"),
        set: hook("::set"),
        is_promoted: property.is_promoted,
        is_virtual: property.is_virtual,
        attributes: property.attributes.clone(),
        scope: class.scope.clone(),
        declared_in: class.name().clone(),
    }
}

fn agree(world: &dyn World, class: &mut Class, parents: &[Rc<Class>]) {
    for parent in parents.iter().flat_map(|parent| parent.properties.values()) {
        let Some(own) = class.properties.get_mut(&parent.name) else { continue };
        if parent.flags.visibility != Visibility::Private && Rc::ptr_eq(&own.scope, &class.scope) {
            *own = Rc::new(joined(world, own, parent));
        }
    }
}

fn joined(world: &dyn World, own: &Property, parent: &Property) -> Property {
    let is_virtual = own.is_virtual && parent.is_virtual;
    let is_abstract = |hook: &FunctionId| world.routine(*hook).signature.flags.is_abstract;
    let get = parent.get.filter(|hook| is_virtual || !is_abstract(hook));
    let set = parent.set.filter(|hook| is_virtual || own.flags.is_readonly || !is_abstract(hook));

    Property { is_virtual, get: own.get.or(get), set: own.set.or(set), ..own.clone() }
}

fn enum_properties(class: &Class) -> Vec<Property> {
    if class.declaration.kind != ClassKind::Enum {
        return vec![];
    }
    let fields = [("name", Some(Type::Text)), ("value", class.declaration.backing.clone())];
    let present = fields.into_iter().filter(|(_, hint)| hint.is_some());

    present
        .map(|(name, hint)| Property {
            name: name.into(),
            flags: Flags { is_readonly: true, has_visibility: true, ..Flags::default() },
            hint,
            default: None,
            get: None,
            set: None,
            is_promoted: false,
            is_virtual: false,
            attributes: vec![],
            scope: class.scope.clone(),
            declared_in: class.name().clone(),
        })
        .collect()
}

fn inherit(class: &mut Class, parents: &[Rc<Class>]) {
    for property in parents.iter().flat_map(|parent| parent.properties.values()) {
        if property.flags.visibility != Visibility::Private {
            class.properties.entry(property.name.clone()).or_insert_with(|| property.clone());
        }
    }
}
