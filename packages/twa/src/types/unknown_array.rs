use super::Environment;
use super::Kind;
use super::Rc;
use super::Type;
use super::Types;
use super::UNTYPED;
use crate::ast::expression::Argument;
use crate::error::Error;
use crate::error::Result;
use crate::library::callback_position;
use crate::php::{Order, facts};

impl Types<'_> {
    pub fn unknown_array(&self, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Option<Type>> {
        let mut kinds = vec![];
        for argument in arguments {
            kinds.push(self.of(&argument.value, environment)?);
        }
        if let Some(order) = facts(name).order() {
            return self.changed_array(name, order, arguments, &kinds).map(Some);
        }
        let array = &kinds[1 - callback_position(name)];
        if array.kind == Kind::Never {
            return Ok(Some(array.clone()));
        }
        let has_closure = kinds.iter().any(|kind| !kind.closures.is_empty());
        if array.kind != Kind::Opaque || !has_closure && name != "array_filter_true" || !self.are_passive(name, &kinds)? {
            return Ok(None);
        }

        Ok(Some(if name == "array_reduce" || !self.is_data(array)? { Kind::Opaque.into() } else { Type::opaque("array") }))
    }

    fn changed_array(&self, name: &str, order: Order, arguments: &[Argument], kinds: &[Type]) -> Result<Type> {
        let array = &kinds[0];
        let takes_callback = facts(name).has_callback();
        if array.kind == Kind::Never {
            return Ok(if order == Order::List { Type::list(Some(Type::opaque(UNTYPED))) } else { Type::opaque("array") });
        }
        if !self.is_sortable(array)? && (takes_callback || array.kind == Kind::Array) {
            return Err(Error::at(&arguments[0].value.at, format!("Unsupported {name}() of an array with values that are not data")));
        }
        if takes_callback && (kinds.iter().all(|kind| kind.closures.is_empty()) || !self.are_passive(name, kinds)?) {
            return Err(Error::at(&arguments[1].value.at, format!("Unsupported callback of {name}() that can have an effect or throw an exception")));
        }

        Ok(match array.kind {
            Kind::Array if order == Order::List && !array.nullable => Type::list(array.element.as_deref().map(Type::unknown)),
            Kind::Opaque if !self.is_data(array)? => Kind::Opaque.into(),
            _ => Type::opaque("array"),
        })
    }

    fn are_passive(&self, name: &str, kinds: &[Type]) -> Result<bool> {
        for closure in kinds.iter().flat_map(|kind| &kind.closures) {
            let returned = self.returned(closure)?;
            let gives_data = name != "array_map" || returned.is(&[Kind::Mixed]) || returned.is_plain() || self.is_data(&returned)?;
            if !gives_data || !self.is_passive_body(closure, &mut vec![])? {
                return Ok(false);
            }
        }

        Ok(true)
    }
}
