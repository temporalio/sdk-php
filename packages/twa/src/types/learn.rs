use super::Types;
use super::call::parameter_key;
use super::environment::Environment;
use super::kind::Kind;
use super::property::property_key;
use super::shape::{Objects, Type};
use crate::ast::{Argument, Function, Parameter};
use crate::compiler::CONSTRUCTOR;
use crate::error::{Error, Result};
use crate::types::options::DEEPEST_LEARNED;
use std::rc::Rc;

const MESSAGE_OF: &str = "message ";
const MAXIMUM_DEPTH: usize = 16;
pub(super) const RESULT_OF: &str = "result ";

impl<'a> Types<'a> {
    pub fn learn_parameter(&self, function: &Function, parameter: &Parameter, passed: Type) -> Result<()> {
        self.learn(parameter_key(function, parameter), self.parameter(parameter)?, passed);

        Ok(())
    }

    pub fn learn_property(&self, class: &str, property: &crate::ast::Property, passed: Type) -> Result<()> {
        let declared = self.declared(property.hint.as_ref())?;
        let place = property_key(&property.scope, &property.name);
        let learned = self.unknown.borrow().get(&place).cloned();
        let documented = property.doc.as_ref().map(|doc| self.documented_list(doc)).transpose()?;
        let is_decoded = learned.is_some() && documented.is_some_and(|list| list.objects != Objects::None);
        if passed.is_opaque() || is_decoded || !declared.is(&[Kind::Mixed, Kind::Array]) {
            self.learn(place, declared, passed);
            return Ok(());
        }
        let known = self.property(class, &property.name)?;
        let joined = learned.iter().cloned().fold(known.clone().join(passed), Type::join).without_keys();
        if ![Some(known), learned].iter().flatten().any(|known| known.is_as_known_as(&joined)) {
            if joined.depth() > MAXIMUM_DEPTH {
                return Err(Error::at(&property.at, format!("Unsupported property ${} that gets its own value in an array", property.name)));
            }
            self.unknown.borrow_mut().insert(place, joined);
            self.found_unknown.set(true);
        }

        Ok(())
    }

    pub fn learn_elements(&self, property: &crate::ast::Property, passed: Type) {
        let place = property_key(&property.scope, &property.name);
        let known = self.unknown.borrow().get(&place).cloned();
        let joined = known.iter().cloned().fold(passed, |passed, known| known.join(passed));
        let kind = if joined.depth() > DEEPEST_LEARNED { Type { objects: joined.objects, ..Type::list(Some(Kind::Mixed.into())) } } else { joined };
        let has_mixed_elements = |kind: &Type| kind.kind == Kind::Array && kind.element.as_ref().is_some_and(|element| element.kind == Kind::Mixed);
        let says_the_same = |known: &Type| known.nullable == kind.nullable && has_mixed_elements(known) && has_mixed_elements(&kind);
        if !known.is_some_and(|known| known.is_as_known_as(&kind) || says_the_same(&known)) {
            self.unknown.borrow_mut().insert(place, kind);
            self.found_unknown.set(true);
        }
    }

    pub fn learn_message(&self, class: &str) {
        self.learn(format!("{MESSAGE_OF}{class}"), Kind::String.into(), Type::opaque("string"));
    }

    pub fn learn_result(&self, name: &str) {
        self.learn(format!("{RESULT_OF}{name}"), Kind::String.into(), Type::opaque("string"));
    }

    pub(crate) fn has_unknown_message(&self, caught: &str) -> Result<bool> {
        for place in self.unknown.borrow().keys() {
            if let Some(class) = place.strip_prefix(MESSAGE_OF)
                && self.project.is_a(class, caught)?
            {
                return Ok(true);
            }
        }

        Ok(false)
    }

    pub(super) fn learn(&self, place: String, declared: Type, passed: Type) {
        if declared.kind == Kind::Closure && !passed.closures.is_empty() {
            let known = self.unknown.borrow().get(&place).cloned();
            let count = known.as_ref().map_or(0, |known| known.closures.len());
            let joined = known.into_iter().fold(passed, |passed, known| known.join(passed));
            if joined.closures.len() > count {
                self.unknown.borrow_mut().insert(place, joined);
                self.found_unknown.set(true);
            }
            return;
        }
        if !passed.is_opaque() {
            return;
        }
        let kind = match declared.is(&[Kind::Mixed, Kind::Array]) {
            true => passed.without_keys(),
            false if passed.tells_null() => Type { nullable: passed.nullable, hides_null: false, decoded: passed.decoded, ..Type::unknown(&declared) },
            false => Type { decoded: passed.decoded, ..Type::unknown(&declared) },
        };
        let known = self.unknown.borrow().get(&place).cloned();
        let kind = known.iter().cloned().fold(kind, Type::join_written);
        if !known.is_some_and(|known| known.is_as_known_as(&kind)) {
            self.unknown.borrow_mut().insert(place, kind);
            self.found_unknown.set(true);
        }
    }

    pub(super) fn learn_promoted(&self, class: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<()> {
        let Some(constructor) = self.project.method(class, CONSTRUCTOR)?.filter(|_| self.project.is_own(class)) else { return Ok(()) };
        if constructor.parameters.iter().all(|parameter| self.declared(parameter.hint.as_ref()).is_ok_and(|kind| kind.kind != Kind::Closure)) {
            return Ok(());
        }
        let called = self.call(class, &constructor, arguments, environment)?;
        for parameter in constructor.parameters.iter().filter(|parameter| parameter.promoted) {
            if let (Some(passed), Some(property)) = (called.parameters.get(&parameter.name), self.project.property(class, &parameter.name)?) {
                self.learn_property(class, &property, passed.clone())?;
            }
        }

        Ok(())
    }
}

impl Type {
    pub fn is_as_known_as(&self, other: &Self) -> bool {
        let is_same_element = match (&self.element, &other.element) {
            (Some(left), Some(right)) => left.is_as_known_as(right),
            (left, right) => left.is_none() && right.is_none(),
        };

        let has_same_keys = match (&self.keys, &other.keys) {
            (Some(left), Some(right)) => {
                left.len() == right.len() && left.iter().all(|(name, kind)| other.key(name).is_some_and(|known| kind.is_as_known_as(&known)))
            }
            (left, right) => left.is_none() && right.is_none(),
        };

        is_same_element
            && has_same_keys
            && (self.kind, &self.class, self.nullable, self.hides_null, self.decoded, self.mixes_data)
                == (other.kind, &other.class, other.nullable, other.hides_null, other.decoded, other.mixes_data)
    }
}

impl<'a> Types<'a> {
    pub fn learn_unknown_input(&self) {
        if !self.has_unknown_input.replace(true) {
            self.found_unknown.set(true);
        }
    }
}
