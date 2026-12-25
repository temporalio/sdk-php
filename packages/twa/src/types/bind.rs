use super::environment::Environment;
use super::kind::Kind;
use super::shape::{Objects, Type};
use super::{Types, UNTYPED};
use crate::ast::{Argument, At, Expr, Node, Parameter};
use crate::error::{Error, Result};
use crate::php::facts;
use crate::types::function::declared_result;
use crate::types::function::is_known_function;
use std::collections::HashSet;
use std::rc::Rc;

pub enum Misbinding {
    Repeated(String),
    Overwrites(String),
    Unknown(String, At),
    Refused(At, &'static str),
}

impl Types<'_> {
    pub(super) fn unpacked_function(&self, at: &At, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        let kind = match name {
            "count" | "abs" | "min" | "max" => Type::opaque("int"),
            _ if is_known_function(name) && matches!(facts(name).result(), Some("int" | "string" | "bool")) => declared_result(name),
            _ if facts(name).has_callback() || facts(name).can_write() => {
                return Err(Error::at(
                    at,
                    format!("Unsupported argument unpacking for the function {name}(), which can call a function or change an argument"),
                ));
            }
            _ => {
                let types = arguments.iter().map(|argument| self.given(&argument.value, environment)).collect::<Result<Vec<_>>>()?;
                return self.unknown_function(name, arguments, &types);
            }
        };
        for argument in arguments {
            let Node::Unpack(value) = &argument.value.node else {
                self.of(&argument.value, environment)?;
                continue;
            };
            let unpacked = self.of(value, environment)?;
            if unpacked.kind != Kind::Array || unpacked.nullable {
                self.given(&argument.value, environment)?;
            }
        }

        Ok(kind)
    }
}

impl<'a> Types<'a> {
    pub fn given(&self, argument: &Expr, environment: &Rc<Environment>) -> Result<Type> {
        let Node::Unpack(list) = &argument.node else { return self.of(argument, environment) };
        let kind = self.of(list, environment)?;
        let is_list = match (&kind.element, kind.kind) {
            (Some(element), Kind::Array) => element.objects == Objects::None && element.kind != Kind::Object && self.is_value(element)?,
            (None, Kind::Array) => true,
            _ => self.is_data(&kind)?,
        };
        if kind.nullable || !is_list || kind.objects != Objects::None {
            return Err(Error::at(&argument.at, "Unsupported argument unpacking of a value that is not an array of data"));
        }

        Ok(Type::opaque(UNTYPED))
    }

    pub fn has_unknown_rest(&self, arguments: &[Argument], position: usize, environment: &Rc<Environment>) -> Result<bool> {
        for (index, argument) in arguments.iter().enumerate() {
            if let Node::Unpack(list) = &argument.value.node
                && (index < position || self.of(list, environment)?.is_opaque())
            {
                return Ok(true);
            }
        }

        Ok(false)
    }
}

pub fn argument<'a>(arguments: &'a [Argument], position: usize, name: &str) -> Option<&'a Expr> {
    arguments
        .iter()
        .enumerate()
        .find(|(index, argument)| match &argument.name {
            Some(other) => other == name,
            None => *index == position,
        })
        .map(|(_, argument)| &argument.value)
}

pub fn bind(parameters: &[Parameter], arguments: &[Argument]) -> std::result::Result<Vec<Option<usize>>, Misbinding> {
    let positional = arguments.iter().take_while(|argument| argument.name.is_none()).count();
    let unpacked = arguments.iter().position(is_unpacked).unwrap_or(usize::MAX);
    let given = |index: usize| (index < positional || index >= unpacked).then_some(index.min(unpacked));
    let mut bound: Vec<Option<usize>> = parameters.iter().enumerate().map(|(index, parameter)| given(index).filter(|_| !parameter.variadic)).collect();
    let mut named = HashSet::new();
    for (offset, argument) in arguments[positional..].iter().enumerate() {
        let at = argument.value.at.clone();
        let Some(name) = &argument.name else { return Err(Misbinding::Refused(at, "positional argument after a named argument in argument unpacking")) };
        if !named.insert(name) {
            return Err(Misbinding::Repeated(name.clone()));
        }
        if parameters.iter().any(|parameter| parameter.variadic) {
            return Err(Misbinding::Refused(at, "named argument of a call with a variadic parameter"));
        }
        if arguments[..positional].iter().any(|argument| matches!(argument.value.node, Node::Unpack(_))) {
            return Err(Misbinding::Refused(at, "named argument after argument unpacking"));
        }
        match parameters.iter().position(|parameter| parameter.name == *name) {
            None => return Err(Misbinding::Unknown(name.clone(), at)),
            Some(index) if bound[index].is_some() => return Err(Misbinding::Overwrites(name.clone())),
            Some(index) => bound[index] = Some(positional + offset),
        }
    }

    Ok(bound)
}

pub fn variadic(declared: Type, passed: Vec<Type>) -> Type {
    Type::list(Some(passed.into_iter().reduce(Type::join).unwrap_or(declared)))
}

pub(super) fn is_place(expression: &Expr) -> bool {
    matches!(expression.node, Node::Variable(_) | Node::Property { .. } | Node::Index { .. })
}

pub fn is_unpacked(argument: &Argument) -> bool {
    matches!(argument.value.node, Node::Unpack(_))
}
