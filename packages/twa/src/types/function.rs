use super::Types;
use super::UNTYPED;
use super::bind::{argument, is_place};
use super::environment::Environment;
use super::kind::Kind;
use super::shape::{Objects, Type};
use crate::ast::{Argument, Expr, Function, Node};
use crate::error::{Error, Result};
use crate::functions;
use crate::php::Elements;
use crate::php::facts;
use crate::types::expression::is_unknown_array;
use crate::types::membership::membership;
use std::collections::HashMap;
use std::rc::Rc;

impl<'a> Types<'a> {
    pub(super) fn function(&self, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        if let Some(read) = self.key_read(name, arguments, environment)? {
            return Ok(read.kind);
        }
        if let Some(argument) = arguments.iter().find(|argument| matches!(argument.value.node, Node::Unpack(_))) {
            return self.unpacked_function(&argument.value.at, name, arguments, environment);
        }
        let mut types = vec![];
        for argument in arguments {
            types.push(self.of(&argument.value, environment)?);
        }
        if let ("count", Some(counted)) = (name, types.first())
            && self.has_unknown_count(counted)?
        {
            return Ok(Type::opaque("int"));
        }
        if facts(name).elements(types.len()).is_some_and(Elements::changes_the_argument)
            && let Some(element) = types.first().map(|list| self.unknown_element(list)).transpose()?.flatten()
        {
            return Ok(element);
        }
        if let Some(elements) = facts(name).elements(types.len()) {
            return Ok(moved_type(elements, &types));
        }
        if let Some(result) = functions::find(name).and_then(|function| function.result) {
            return Ok(result(&types));
        }
        if let ("in_array", [needle, array, ..]) = (name, &types[..])
            && membership(arguments, needle, array).is_some()
        {
            return Ok(Kind::Bool.into());
        }
        if facts(name).takes().is_some() {
            return self.safe_function(name, arguments, &types);
        }

        self.unknown_function(name, arguments, &types)
    }

    pub(super) fn is_sortable(&self, kind: &Type) -> Result<bool> {
        match &kind.element {
            Some(element) if kind.kind == Kind::Array && !kind.holds_data() => self.is_sortable(element),
            _ => Ok(kind.holds_data() || self.is_data(kind)?),
        }
    }

    pub(super) fn unknown_function(&self, name: &str, arguments: &[Argument], types: &[Type]) -> Result<Type> {
        Ok(match name {
            _ if !facts(name).is_known() => Type::opaque(UNTYPED),
            _ => {
                let shared = |kind: &Type| {
                    let is_mixed = kind.kind == Kind::Mixed && kind.class.as_deref() != Some("float");
                    is_mixed || kind.objects != Objects::None || kind.is(&[Kind::Object, Kind::Closure])
                };
                let changes = |position: usize, argument: &Argument| {
                    let reference = match argument.name {
                        Some(_) => facts(name).can_write(),
                        None => facts(name).writes(position),
                    };
                    reference && is_place(&argument.value)
                };
                let mut passed = arguments.iter().zip(types).enumerate();
                if let Some((_, (argument, _))) = passed.find(|(position, (argument, kind))| changes(*position, argument) || shared(kind)) {
                    let reason = format!("Unsupported variable argument of the built-in function {name}(), which the model does not know");
                    return Err(Error::at(&argument.value.at, reason));
                }
                let callbacks = facts(name).callbacks(arguments.len());
                let mut given = callbacks.iter().filter_map(|place| argument(arguments, place.position, place.name));
                if let Some(callback) = given.find(|callback| !is_built_in_callback(callback) && !has_built_in_callbacks(name, callback)) {
                    return Err(Error::at(&callback.at, format!("Unsupported callback of {name}() that the model does not know")));
                }
                declared_result(name)
            }
        })
    }
}

pub fn is_described_function(name: &str) -> bool {
    facts(name).elements(0).is_some() || functions::find(name).is_some_and(|function| function.result.is_some())
}

pub fn item_callback(callback: &Rc<Function>, item: Type, environment: &Rc<Environment>) -> Rc<Environment> {
    let parameters = HashMap::from([(callback.parameters[0].name.clone(), item)]);

    Environment::new(&environment.class, environment.scope.clone(), callback.clone(), parameters, Some(environment.clone()))
}

fn is_built_in_callback(callback: &Expr) -> bool {
    match &callback.node {
        Node::Null => true,
        Node::String(name) => facts(name).is_known() && !facts(name).has_callback(),
        _ => false,
    }
}

fn has_built_in_callbacks(name: &str, callbacks: &Expr) -> bool {
    match &callbacks.node {
        Node::Array(items) if facts(name).has_a_list_of_callbacks() => items.iter().flatten().all(|item| is_built_in_callback(&item.value)),
        _ => false,
    }
}

fn moved_type(elements: Elements, types: &[Type]) -> Type {
    let first = types.first().cloned().unwrap_or_else(|| Kind::Mixed.into());
    let has_unknown_objects = types.iter().any(|kind| matches!(kind.objects, Objects::Keys(_) | Objects::Unknown));
    match elements {
        Elements::AllButTheFirst | Elements::AllButTheLast => first.without_keys().at_key(None, 0),
        Elements::Keys if is_unknown_array(&first) => Type::opaque("array"),
        Elements::Keys => Type::list(Some(Type::data_mix())),
        _ if has_unknown_objects => Type { objects: Objects::Unknown, ..first }.without_keys(),
        Elements::All | Elements::Reversed => first.without_keys(),
        Elements::Joined if types.iter().any(Type::is_opaque) => Type::opaque("array"),
        Elements::Joined => {
            let merged = types.iter().cloned().reduce(Type::join).unwrap_or_else(|| Type::list(None));
            let is_renumbered = merged.keys.iter().any(|keys| keys.iter().any(|(key, _)| key.parse::<i64>().is_ok()));
            if is_renumbered { merged.without_keys() } else { merged }
        }
    }
}

pub(super) fn declared_result(name: &str) -> Type {
    match facts(name).result() {
        Some(result @ ("int" | "string" | "bool" | "float" | "array")) => Type::opaque(result),
        Some("true" | "false") => Type::opaque("bool"),
        _ => Type::opaque(UNTYPED),
    }
}

pub fn is_known_function(name: &str) -> bool {
    is_described_function(name) || facts(name).takes().is_some()
}
