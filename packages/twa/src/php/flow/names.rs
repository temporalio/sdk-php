use super::functions::without_a_dollar;
use super::{ANY_PROPERTY, ANY_VARIABLE, NO_NAME, Reader};
use crate::flow::{Name, Value};
use crate::graph::Reason;
use crate::php::owner::Owner;
use crate::php::reason::ANY_CLASS;
use mago_span::HasSpan;
use mago_syntax::cst::{
    Access, ClassLikeMemberSelector, Expression, StaticPropertyAccess, Variable,
};
use mago_word::word;

pub const OBJECT: &[u8] = b"$this";

pub struct Target {
    pub line: u32,
    pub name: Result<Name, Reason>,
    pub adds: bool,
    pub calls: Vec<u32>,
}

impl Target {
    pub fn of(name: Name, line: u32) -> Self {
        Self {
            line,
            name: Ok(name),
            adds: false,
            calls: vec![],
        }
    }

    pub fn value(&self) -> Value {
        match &self.name {
            Ok(name) if self.adds => Value::Name(name.clone()).item(),
            Ok(name) => Value::Name(name.clone()),
            Err(_) => Value::NotKnown,
        }
    }
}

impl<'arena> Reader<'_, '_, 'arena> {
    pub(super) fn target(&mut self, expression: &'arena Expression<'arena>) -> Target {
        let expression = expression.unparenthesized();
        let line = self.body.line(expression.span());
        let mut calls = vec![];
        let mut adds = false;
        let name = match expression {
            Expression::Variable(Variable::Direct(variable)) => {
                calls = self.sites.take(variable.span());
                Ok(Name::Local(without_a_dollar(variable.name)))
            }
            Expression::Variable(variable) => {
                self.variable(variable);
                Err(ANY_VARIABLE)
            }
            Expression::Access(Access::StaticProperty(access)) => {
                self.class(access.class);
                self.static_name(access).ok_or(ANY_CLASS)
            }
            Expression::Access(Access::Property(access)) => {
                let object = self.target(access.object);
                self.selector(&access.property);
                calls = object.calls;
                calls.extend(self.sites.take(access.property.span()));
                match field(access.object, &access.property) {
                    Some(name) => Ok(name),
                    None if is_this(access.object) => Err(ANY_PROPERTY),
                    None => {
                        adds = true;
                        object.name
                    }
                }
            }
            Expression::ArrayAccess(access) => {
                let list = self.target(access.array);
                self.value(access.index);
                calls = list.calls;
                calls.extend(self.sites.take(access.array.span()));
                adds = true;
                list.name
            }
            Expression::ArrayAppend(append) => {
                let list = self.target(append.array);
                calls = list.calls;
                calls.extend(self.sites.take(append.array.span()));
                adds = true;
                list.name
            }
            expression => {
                self.value(expression);
                Err(NO_NAME)
            }
        };
        Target {
            line,
            name,
            adds,
            calls,
        }
    }

    pub(super) fn static_name(&self, access: &'arena StaticPropertyAccess<'arena>) -> Option<Name> {
        let Variable::Direct(property) = &access.property else {
            return None;
        };
        let owners = self.body.owners(access.class);
        let [Ok(owner)] = owners.as_slice() else {
            return None;
        };
        let (Owner::Exactly(class) | Owner::AnyOf(class)) = owner;
        let declaring = class.declaring_property_ids.get(&word(property.name));
        let class = declaring.unwrap_or(&class.name);
        Some(Name::Static {
            class: self.body.original_name(class.as_bytes()),
            name: without_a_dollar(property.name),
        })
    }
}

pub fn field(object: &Expression, property: &ClassLikeMemberSelector) -> Option<Name> {
    match property {
        ClassLikeMemberSelector::Identifier(name) if is_this(object) => Some(Name::Field(
            String::from_utf8_lossy(name.value).into_owned(),
        )),
        _ => None,
    }
}

pub fn is_this(object: &Expression) -> bool {
    matches!(
        object.unparenthesized(),
        Expression::Variable(Variable::Direct(variable)) if variable.name == OBJECT
    )
}
