use super::super::object::title;
use super::super::property::word;
use super::super::{Engine, Outcome};
use super::access::{rank, weaker};
use std::rc::Rc;
use twa_ir::graph::Name;
use twa_php::declaration::{ClassKind, Signature, Visibility};
use twa_php::index::class::{Class, Method};

const CONSTRUCTOR: &str = "__construct";

pub fn has_mark(signature: &Signature, name: &str) -> bool {
    signature.attributes.iter().any(|attribute| attribute.name.eq_ignore_ascii_case(name))
}

impl Engine<'_> {
    pub(super) fn check_methods(&mut self, class: &Class) -> Outcome<()> {
        for id in &class.declaration.methods {
            let name = self.compiled[id.0 as usize].routine.name.clone();
            let method = &class.methods[&*name.to_ascii_lowercase()];
            if method.function != *id {
                let message = format!("Cannot redeclare {}::{}()", class.name(), method.name);

                return Err(self.class_fatal(&class.declaration, message));
            }
        }
        if let Some(parent) = &class.parent {
            self.check_inherited_methods(class, parent, |method| &method.declared_in)?;
        }
        self.check_composition(class)?;
        for method in &class.fulfilled {
            let own = &class.methods[&*method.name.to_ascii_lowercase()];
            if own.declared_in != *class.name() && rank(own.flags.visibility) > rank(method.flags.visibility) {
                return Err(self.unknown("TraitUse", "a method of a trait with less access than an abstract method"));
            }
            self.check_method(class, (own, &own.scope.class), (method, &method.declared_in), false)?;
        }
        for interface in &class.interfaces {
            self.check_inherited_methods(class, interface, |method| &method.scope.class)?;
        }

        self.check_override(class)
    }

    fn check_inherited_methods(&mut self, class: &Class, parent: &Class, owner: fn(&Method) -> &Name) -> Outcome<()> {
        for (name, method) in &parent.methods {
            let own = &class.methods[name];
            if !Rc::ptr_eq(own, method) {
                self.check_method(class, (own, owner(own)), (method, &method.scope.class), true)?;
            }
        }

        Ok(())
    }

    fn check_override(&mut self, class: &Class) -> Outcome<()> {
        let is_marked = |method: &&Rc<Method>| Rc::ptr_eq(&method.scope, &class.scope) && has_mark(&method.signature, "Override");
        for method in class.methods.values().filter(is_marked).filter(|_| class.declaration.kind != ClassKind::Trait) {
            let name = method.name.to_ascii_lowercase();
            let is_open = |known: &Rc<Method>| known.flags.is_abstract || known.flags.visibility != Visibility::Private && name != CONSTRUCTOR;
            let has_parent = class.parent.iter().chain(&class.interfaces).any(|parent| parent.methods.get(&*name).is_some_and(is_open));
            let is_asked = class.traits.iter().any(|used| used.methods.get(&*name).is_some_and(|known| known.flags.is_abstract));
            if !has_parent && !is_asked {
                let message = format!("{}::{}() has #[\\Override] attribute, but no matching parent method exists", title(class.name()), method.name);

                return Err(self.fatal_at(message, &class.declaration.path, method.signature.line));
            }
        }

        Ok(())
    }

    pub(super) fn check_method(&mut self, class: &Class, own: (&Method, &Name), parent: (&Method, &Name), checks_access: bool) -> Outcome<()> {
        let ((own, owner), (parent, other)) = (own, parent);
        let (new, old) = (own.flags, parent.flags);
        let is_constructor = parent.name.eq_ignore_ascii_case(CONSTRUCTOR);
        if old.visibility == Visibility::Private && !old.is_abstract && !is_constructor {
            return Ok(());
        }
        let (name, owner, other) = (&own.name, title(owner), title(other));
        let kind = if name.starts_with('$') { "property hook" } else { "method" };
        let message = if old.is_final {
            format!("Cannot override final {kind} {other}::{name}()")
        } else if new.is_static && !old.is_static {
            format!("Cannot make non static method {other}::{name}() static in class {owner}")
        } else if !new.is_static && old.is_static {
            format!("Cannot make static method {other}::{name}() non static in class {owner}")
        } else if new.is_abstract && !old.is_abstract {
            format!("Cannot make non abstract method {other}::{name}() abstract in class {owner}")
        } else if is_constructor && !old.is_abstract {
            return match abstract_constructor(class, parent) {
                Some(constructor) => self.check_method(class, (own, &own.scope.class), (&constructor, &constructor.scope.class), checks_access),
                None => Ok(()),
            };
        } else if checks_access && rank(new.visibility) > rank(old.visibility) {
            format!("Access level to {owner}::{name}() must be {} (as in class {other}){}", word(old.visibility), weaker(old.visibility))
        } else {
            return self.check_signature(class, own, parent);
        };

        Err(self.fatal_at(message, &own.signature.path, own.signature.line))
    }
}

fn abstract_constructor(class: &Class, constructor: &Method) -> Option<Rc<Method>> {
    let line = std::iter::successors(Some(class), |class| class.parent.as_deref());
    let owners = line.skip_while(|class| !Rc::ptr_eq(&class.scope, &constructor.scope));
    let mut parents = owners.flat_map(|owner| owner.parent.iter().chain(&owner.interfaces));

    parents.find_map(|parent| parent.methods.get(CONSTRUCTOR).filter(|found| found.flags.is_abstract)).cloned()
}
