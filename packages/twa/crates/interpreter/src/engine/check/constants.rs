use super::super::object::title;
use super::super::property::word;
use super::super::{Engine, Outcome};
use super::access::{rank, weaker};
use super::{capital, kind_word};
use std::rc::Rc;
use twa_php::declaration::{Flags, Visibility};
use twa_php::index::class::{Class, ClassConstant};

impl Engine<'_> {
    pub(super) fn check_constants(&mut self, class: &Class) -> Outcome<()> {
        if let Some(parent) = &class.parent {
            self.check_inherited_constants(class, parent)?;
        }
        for (position, used) in class.traits.iter().enumerate() {
            for constant in used.constants.values() {
                let known = &class.constants[&constant.name];
                if !self.is_same_constant(known, constant)? {
                    let first = class.traits[..position].iter().find(|used| used.constants.contains_key(&constant.name));
                    let first = first.map_or(&known.scope.class, |first| first.name());

                    return Err(self.differs(class, &format!("constant ({})", constant.name), first, used.name()));
                }
            }
        }
        for interface in &class.interfaces {
            self.check_inherited_constants(class, interface)?;
        }

        Ok(())
    }

    fn check_inherited_constants(&mut self, class: &Class, parent: &Class) -> Outcome<()> {
        for constant in parent.constants.values().filter(|constant| constant.flags.visibility != Visibility::Private) {
            let own = &class.constants[&constant.name];
            if !Rc::ptr_eq(own, constant) {
                self.check_constant(class, own, parent, constant)?;
            }
        }

        Ok(())
    }

    fn check_constant(&mut self, class: &Class, own: &ClassConstant, parent: &Class, constant: &ClassConstant) -> Outcome<()> {
        let (kind, name, other) = (class.declaration.kind, title(class.name()), title(parent.name()));
        let message = if !Rc::ptr_eq(&own.scope, &class.scope) {
            let (first, second) = (&own.scope.class, &constant.scope.class);

            format!("{} {name} inherits both {first}::{} and {second}::{}, which is ambiguous", capital(kind), own.name, constant.name)
        } else if rank(own.flags.visibility) > rank(constant.flags.visibility) {
            let (visibility, weaker) = (word(constant.flags.visibility), weaker(constant.flags.visibility));

            format!("Access level to {name}::{} must be {visibility} (as in {} {other}){weaker}", own.name, kind_word(parent.declaration.kind))
        } else if constant.flags.is_final {
            format!("{name}::{} cannot override final constant {}::{}", own.name, title(&constant.scope.class), constant.name)
        } else if constant.hint.is_some() && own.hint != constant.hint {
            return Err(self.unknown("ClassLikeConstant", "a change of the type of a constant"));
        } else {
            return Ok(());
        };

        Err(self.class_fatal(&class.declaration, message))
    }

    fn is_same_constant(&mut self, known: &ClassConstant, other: &ClassConstant) -> Outcome<bool> {
        let flags = |constant: &ClassConstant| Flags { has_visibility: true, ..constant.flags };
        if flags(known) != flags(other) || known.hint != other.hint {
            return Ok(false);
        }

        self.has_same_value(known.value, other.value)
    }
}
