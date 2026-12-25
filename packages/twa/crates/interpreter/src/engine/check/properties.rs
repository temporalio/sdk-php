use super::super::object::title;
use super::super::{Engine, Outcome};
use super::access::rank;
use super::methods::has_mark;
use std::rc::Rc;
use twa_ir::graph::{FunctionId, Name};
use twa_php::declaration::{Flags, Type, Visibility};
use twa_php::index::class::{Class, Method, Property};

fn hook_of(property: &Property, is_set: bool) -> Option<FunctionId> {
    if is_set { property.set } else { property.get }
}

fn is_hooked(property: &Property) -> bool {
    property.get.is_some() || property.set.is_some()
}

fn has_operation(property: &Property, is_set: bool) -> bool {
    let is_stored = !property.is_virtual && (!is_set || !property.flags.is_readonly);

    is_stored || hook_of(property, is_set).is_some()
}

fn is_changed(own: &Property, known: &Property, asked: Option<&Method>) -> bool {
    let (new, old) = (own.flags, known.flags);
    let old_access = old.write_visibility.unwrap_or(old.visibility);
    let is_limited = new.is_readonly && !old.is_readonly && new.visibility == Visibility::Public;
    let new_access = new.write_visibility.or(is_limited.then_some(Visibility::Protected));
    let is_read_only = known.is_virtual && known.get.is_some() && known.set.is_none();
    let takes_other = |set: &Method| set.signature.parameters.first().is_some_and(|parameter| parameter.hint != own.hint);
    let hint = |property: &Property| property.hint.as_ref().map(|hint| property.scope.hint(hint));

    old.is_final
        || old.is_abstract && asked.is_some_and(takes_other)
        || new.is_static != old.is_static
        || new.is_readonly != old.is_readonly && !old.is_abstract
        || new_access.is_some_and(|new| rank(new) > rank(old_access)) && !is_read_only
        || rank(new.visibility) > rank(old.visibility)
        || hint(own) != hint(known)
}

struct Earlier<'c> {
    owner: &'c Name,
    flags: Flags,
    hint: &'c Option<Type>,
    default: Option<FunctionId>,
    is_hooked: bool,
}

fn earlier<'c>(class: &'c Class, used: &Class, name: &Name) -> Option<Earlier<'c>> {
    let own = class.declaration.properties.iter().find(|own| own.name == *name).map(|own| Earlier {
        owner: class.name(),
        flags: Flags { is_readonly: own.flags.is_readonly || class.declaration.flags.is_readonly, ..own.flags },
        hint: &own.hint,
        default: own.default,
        is_hooked: !own.hooks.is_empty(),
    });
    let of = |owner: &'c Class| {
        let known = owner.properties.get(name)?;

        Some(Earlier { owner: owner.name(), flags: known.flags, hint: &known.hint, default: known.default, is_hooked: is_hooked(known) })
    };
    let inherited = || class.parent.as_deref().and_then(of).filter(|known| known.flags.visibility != Visibility::Private);
    let mut before = class.traits.iter().take_while(|each| !std::ptr::eq(&raw const ***each, used));

    own.or_else(inherited).or_else(|| before.find_map(|used| of(used)))
}

impl Engine<'_> {
    pub(super) fn hooks(&self, property: &Property) -> [Option<Method>; 2] {
        [property.get, property.set].map(|hook| {
            let function = &self.compiled[hook?.0 as usize];

            Some(Method {
                name: function.routine.name.clone(),
                function: hook?,
                signature: function.signature.clone(),
                flags: function.signature.flags,
                scope: property.scope.clone(),
                declared_in: property.declared_in.clone(),
            })
        })
    }

    pub(super) fn check_properties(&mut self, class: &Class) -> Outcome<()> {
        for used in &class.traits {
            self.check_trait_properties(class, used)?;
        }
        for parent in class.parent.iter().chain(&class.interfaces) {
            for known in parent.properties.values().filter(|known| known.flags.visibility != Visibility::Private) {
                let own = &class.properties[&known.name];
                if !Rc::ptr_eq(own, known) {
                    self.check_property(class, own, known)?;
                }
            }
        }
        for property in class.properties.values().filter(|property| Rc::ptr_eq(&property.scope, &class.scope)) {
            if property.flags.is_static && property.flags.write_visibility.is_some() {
                return Err(self.unknown("Property", "a static property with its own write limit"));
            }
            if is_hooked(property) {
                self.check_hooks(class, property)?;
            }
        }

        Ok(())
    }

    fn check_trait_properties(&mut self, class: &Class, used: &Class) -> Outcome<()> {
        for property in used.properties.values() {
            if class.declaration.flags.is_readonly && !property.flags.is_readonly {
                let message =
                    format!("Readonly class {} cannot use trait with a non-readonly property {}::${}", title(class.name()), used.name(), property.name);

                return Err(self.class_fatal(&class.declaration, message));
            }
            let Some(known) = earlier(class, used, &property.name) else { continue };
            if known.is_hooked || is_hooked(property) {
                return Err(self.unknown("PropertyHook", "a hooked property of a trait and a class"));
            }
            let flags = |flags: Flags| Flags { has_visibility: true, ..flags };
            let is_same = flags(known.flags) == flags(property.flags) && *known.hint == property.hint;
            if !is_same || !self.has_same_value(known.default, property.default)? {
                return Err(self.differs(class, &format!("property (${})", property.name), known.owner, used.name()));
            }
        }

        Ok(())
    }

    fn check_property(&mut self, class: &Class, own: &Property, known: &Property) -> Outcome<()> {
        let (new, old) = (self.hooks(own), self.hooks(known));
        let is_open = |is_set: bool| hook_of(known, is_set).is_some() && !has_operation(own, is_set);
        if is_changed(own, known, old[1].as_ref()) || is_open(false) || is_open(true) {
            return Err(self.unknown("Property", format!("a changed declaration of the property ${}", own.name)));
        }
        for (new, old) in new.into_iter().zip(old).filter_map(|(new, old)| new.zip(old)) {
            if new.function != old.function {
                self.check_method(class, (&new, &new.scope.class), (&old, &old.scope.class), true)?;
            }
        }

        Ok(())
    }

    fn check_hooks(&mut self, class: &Class, property: &Property) -> Outcome<()> {
        let hooks = self.hooks(property);
        let shares = hooks[0].as_ref().is_some_and(|get| get.signature.returns_reference);
        if property.is_virtual && property.default.is_some() || shares && !property.is_virtual && property.set.is_some() {
            return Err(self.unknown("PropertyHook", "hooks that do not agree with the property"));
        }
        let parents: Vec<_> = class.parent.iter().chain(&class.interfaces).filter_map(|parent| parent.properties.get(&property.name)).collect();
        for (is_set, hook) in [false, true].into_iter().zip(&hooks) {
            let is_inherited = parents.iter().any(|parent| hook_of(parent, is_set) == hook_of(property, is_set));
            let Some(hook) = hook.as_ref().filter(|_| !is_inherited) else { continue };
            let is_known = parents.iter().any(|known| known.flags.visibility != Visibility::Private && has_operation(known, is_set));
            if has_mark(&hook.signature, "Override") && !is_known {
                return Err(self.unknown("PropertyHook", "the attribute Override without a parent"));
            }
            let wide = hook.signature.parameters.first().and_then(|parameter| parameter.hint.as_ref()).map(|hint| property.scope.hint(hint));
            let narrow = property.hint.as_ref().map(|hint| property.scope.hint(hint));
            let fits = narrow == wide || narrow.zip(wide.as_ref()).is_some_and(|(narrow, wide)| self.is_narrower(&narrow, wide, class) == Some(true));
            if is_set && wide.is_some() && !fits {
                return Err(self.unknown("PropertyHook", "a type of the parameter that does not agree with the property"));
            }
        }

        Ok(())
    }
}
