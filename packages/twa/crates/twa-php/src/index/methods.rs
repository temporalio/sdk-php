use super::class::{Class, Method};
use super::missing::Gap;
use super::world::World;
use crate::declaration::{Alias, ClassKind, Flags};
use std::rc::Rc;
use twa_ir::graph::{FunctionId, Name};

const ENUM_METHODS: [(&str, &str); 3] = [("UnitEnum", "cases"), ("BackedEnum", "from"), ("BackedEnum", "tryfrom")];

pub fn link(world: &dyn World, class: &mut Class) {
    for id in &class.declaration.methods {
        let method = own_method(world, class, *id);
        class.methods.insert(key(&method.name), Rc::new(method));
    }
    if class.declaration.kind == ClassKind::Enum {
        link_enum_methods(class);
    }
    for method in class.parent.iter().flat_map(|parent| parent.methods.values()) {
        class.methods.entry(key(&method.name)).or_insert_with(|| method.clone());
    }
    link_traits(class);
    for method in class.interfaces.iter().flat_map(|interface| interface.methods.values()) {
        class.methods.entry(key(&method.name)).or_insert_with(|| method.clone());
    }
}

fn own_method(world: &dyn World, class: &Class, id: FunctionId) -> Method {
    let function = world.routine(id);
    let signature = function.signature.clone();

    Method {
        name: function.routine.name.clone(),
        function: id,
        flags: signature.flags,
        signature,
        scope: class.scope.clone(),
        declared_in: class.name().clone(),
    }
}

fn key(name: &str) -> Name {
    name.to_ascii_lowercase().into()
}

fn link_enum_methods(class: &mut Class) {
    for (interface, name) in ENUM_METHODS {
        let source = class.interfaces.iter().find(|known| known.is_named(interface));
        if let Some(method) = source.and_then(|source| source.methods.get(name)) {
            let method = Method { flags: Flags { is_abstract: false, ..method.flags }, ..copy(class, method, method.name.clone()) };
            class.methods.insert(name.into(), Rc::new(method));
        }
    }
}

fn link_traits(class: &mut Class) {
    let declaration = class.declaration.clone();
    let mut added: Vec<(Name, Name)> = vec![];
    for used in class.traits.clone() {
        let is_from = |name: &Name| used.is_named(name);
        let concerns = |rule: &&Alias, name: &Name| rule.method.eq_ignore_ascii_case(name) && rule.class.as_ref().is_none_or(is_from);
        for (name, method) in &used.methods {
            for rule in declaration.aliases.iter().filter(|rule| concerns(rule, name)) {
                if let Some(alias) = &rule.alias {
                    add(class, &mut added, &used, changed(copy(class, method, alias.clone()), rule.flags));
                }
            }
            let is_excluded = declaration.precedences.iter().any(|rule| rule.method.eq_ignore_ascii_case(name) && rule.excluded.iter().any(is_from));
            if !is_excluded {
                let is_same_name = |rule: &&Alias| rule.alias.as_ref().is_none_or(|alias| alias.eq_ignore_ascii_case(name));
                let flags = declaration.aliases.iter().filter(|rule| concerns(rule, name) && is_same_name(rule)).find_map(|rule| rule.flags);
                add(class, &mut added, &used, changed(copy(class, method, method.name.clone()), flags));
            }
        }
    }
}

fn copy(class: &Class, method: &Method, name: Name) -> Method {
    Method {
        name,
        function: method.function,
        signature: method.signature.clone(),
        flags: method.flags,
        scope: class.scope.clone(),
        declared_in: method.declared_in.clone(),
    }
}

fn changed(method: Method, flags: Option<Flags>) -> Method {
    let Some(new) = flags else { return method };
    let visibility = if new.has_visibility { new.visibility } else { method.flags.visibility };
    let flags = Flags { visibility, is_final: method.flags.is_final || new.is_final, ..method.flags };

    Method { flags, ..method }
}

fn add(class: &mut Class, added: &mut Vec<(Name, Name)>, used: &Class, method: Method) {
    let key = key(&method.name);
    let first = added.iter().find(|(known, _)| *known == key).map(|(_, name)| name.clone());
    if let Some(known) = class.methods.get(&key) {
        let is_same = known.function == method.function && known.flags.visibility == method.flags.visibility;
        if is_same && first.is_some() {
            return;
        }
        if method.flags.is_abstract {
            class.fulfilled.push(Rc::new(method));

            return;
        }
        if first.is_none() && Rc::ptr_eq(&known.scope, &class.scope) {
            return;
        }
        if let Some(first) = first {
            if !known.flags.is_abstract {
                class.gaps.push(Gap::Clash { method: method.name, first, second: used.name().clone() });

                return;
            }
            class.fulfilled.push(known.clone());
        }
    }
    added.push((key.clone(), used.name().clone()));
    class.methods.insert(key, Rc::new(method));
}
