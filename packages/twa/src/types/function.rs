use super::arithmetic::sums_integers;
use super::bind::is_place;
use super::environment::Environment;
use super::kind::Kind;
use super::shape::{Objects, Type};
use super::syntax::constant;
use super::{INTEGER_SORTS, Types, UNTYPED};
use crate::ast::{Argument, At, Expr, Function, Node};
use crate::error::{Error, Result};
use crate::format::{Piece, pieces};
use crate::prelude::PRELUDE;
use crate::project::{built_in_result, has_reference_parameter, is_built_in_function, is_reference_parameter};
use crate::{functions, key_order};
use std::collections::HashMap;
use std::rc::Rc;

const SPLICED: [&[Kind]; 3] = [&[Kind::Int], &[Kind::Int, Kind::Null], &[Kind::Array]];

impl<'a> Types<'a> {
    pub(super) fn function(&self, at: &At, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        if self.chunks(name, arguments, environment)? {
            return self.user_method(at, PRELUDE, name, arguments, environment);
        }
        if let Some(read) = self.key_read(name, arguments, environment)? {
            return Ok(read.kind);
        }
        if let Some(argument) = arguments.iter().find(|argument| matches!(argument.value.node, Node::Unpack(_))) {
            return self.unpacked_function(&argument.value.at, name, arguments, environment);
        }
        let mut types = vec![];
        for argument in arguments {
            let kind = self.of(&argument.value, environment)?;
            types.push(if name == "sprintf" && self.has_unknown_text(&kind)? { Type::opaque("string") } else { kind });
        }
        if let ("count", Some(counted)) = (name, types.first())
            && self.has_unknown_count(counted)?
        {
            return Ok(Type::opaque("int"));
        }
        if name == "sprintf" && self.format(arguments, environment).is_none() {
            return Ok(Type::opaque("string"));
        }
        if matches!(name, "array_shift" | "array_pop")
            && let Some(element) = types.first().map(|list| self.unknown_element(list)).transpose()?.flatten()
        {
            return Ok(element);
        }
        if let Some(function) = functions::find(name) {
            return Ok((function.result)(&types));
        }

        self.unknown_function(name, arguments, &types)
    }

    pub fn format(&self, arguments: &[Argument], environment: &Rc<Environment>) -> Option<Vec<Piece>> {
        let format = constant(&arguments.first()?.value, &environment.function);
        let text = self.project.text(format, environment.constant_scope(format)).ok()?;

        pieces(&text).filter(|pieces| !pieces.contains(&Piece::Unknown))
    }

    pub fn unknown_array(&self, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Option<Type>> {
        let mut kinds = vec![];
        for argument in arguments {
            kinds.push(self.of(&argument.value, environment)?);
        }
        let array = &kinds[usize::from(name == "array_map")];
        if array.kind == Kind::Never {
            return Ok(Some(match name {
                "usort" => Type::list(Some(Type::opaque(UNTYPED))),
                "uasort" | "uksort" | "shuffle" | "natsort" => Type::opaque("array"),
                _ if INTEGER_SORTS.contains(&name) && arguments.len() > 1 => Type::opaque("array"),
                _ => array.clone(),
            }));
        }
        let mut is_passive = true;
        for closure in kinds.iter().flat_map(|kind| &kind.closures) {
            let returned = self.returned(closure)?;
            let gives_data = name != "array_map" || returned.is(&[Kind::Mixed]) || returned.is_plain() || self.is_data(&returned)?;
            is_passive &= gives_data && self.is_passive_body(closure, &mut vec![])?;
        }
        let has_closure = kinds.iter().any(|kind| !kind.closures.is_empty());
        if key_order::is_exact(name, arguments, array) {
            return Ok(Some(array.clone()));
        }
        let is_unknown = match name {
            "array_splice" if array.kind == Kind::Array && kinds[1..].iter().zip(SPLICED).all(|(given, kinds)| given.is(kinds)) => false,
            "ksort" | "krsort" | "shuffle" | "natsort" | "array_splice" if array.kind == Kind::Array && array.element.is_some() && !array.is_plain() => {
                return Err(Error::at(&arguments[0].value.at, format!("Unsupported {name}() of an array with values that are not data")));
            }
            "usort" | "uasort" | "uksort" if !self.is_sortable(array)? => {
                return Err(Error::at(&arguments[0].value.at, format!("Unsupported {name}() of an array with values that are not data")));
            }
            "usort" | "uasort" | "uksort" if !is_passive || !has_closure => {
                return Err(Error::at(&arguments[1].value.at, format!("Unsupported callback of {name}() that can have an effect or throw an exception")));
            }
            "usort" if array.kind == Kind::Array && !array.nullable => {
                return Ok(Some(Type::list(array.element.as_deref().map(Type::unknown))));
            }
            "ksort" | "krsort" | "usort" | "uasort" | "uksort" | "shuffle" | "natsort" | "array_splice" | "preg_match" | "preg_match_all" => true,
            _ if INTEGER_SORTS.contains(&name) => (arguments.len() > 1 || !sums_integers(array)) && (array.is_plain() || array.is_opaque()),
            _ if array.kind == Kind::Opaque => is_passive && (has_closure || matches!(name, "end" | "reset" | "array_filter_true")),
            _ => false,
        };
        let result = match name {
            "array_reduce" => Kind::Opaque.into(),
            _ if array.kind == Kind::Opaque && !self.is_data(array)? => Kind::Opaque.into(),
            "end" | "reset" => Type::opaque(UNTYPED),
            _ => Type::opaque("array"),
        };

        Ok(is_unknown.then_some(result))
    }

    fn is_sortable(&self, kind: &Type) -> Result<bool> {
        match &kind.element {
            Some(element) if kind.kind == Kind::Array && !kind.holds_data() => self.is_sortable(element),
            _ => Ok(kind.holds_data() || self.is_data(kind)?),
        }
    }

    pub fn chunks(&self, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<bool> {
        let ("array_chunk", [array, length]) = (name, arguments) else { return Ok(false) };
        if array.name.is_some() || length.name.is_some() || [array, length].iter().any(|argument| matches!(argument.value.node, Node::Unpack(_))) {
            return Ok(false);
        }
        let (array, length) = (self.of(&array.value, environment)?, self.of(&length.value, environment)?);

        Ok(array.kind == Kind::Array && !array.nullable && length.kind == Kind::Int && !length.nullable)
    }

    pub(super) fn unknown_function(&self, name: &str, arguments: &[Argument], types: &[Type]) -> Result<Type> {
        Ok(match name {
            _ if !is_built_in_function(name) => Type::opaque(UNTYPED),
            _ => {
                let shared = |kind: &Type| {
                    let is_mixed = kind.kind == Kind::Mixed && kind.class.as_deref() != Some("float");
                    is_mixed || kind.objects != Objects::None || kind.is(&[Kind::Object, Kind::Closure])
                };
                let changes = |position: usize, argument: &Argument| {
                    let reference = match argument.name {
                        Some(_) => has_reference_parameter(name),
                        None => is_reference_parameter(name, position),
                    };
                    reference && is_place(&argument.value)
                };
                let mut passed = arguments.iter().zip(types).enumerate();
                if let Some((_, (argument, _))) = passed.find(|(position, (argument, kind))| changes(*position, argument) || shared(kind)) {
                    let reason = format!("Unsupported variable argument of the built-in function {name}(), which the model does not know");
                    return Err(Error::at(&argument.value.at, reason));
                }
                let callback = callback_position(name, arguments.len()).and_then(|position| arguments.get(position)).map(|argument| &argument.value);
                if let Some(callback) = callback.filter(|callback| !is_built_in_callback(callback)) {
                    return Err(Error::at(&callback.at, format!("Unsupported callback of {name}() that the model does not know")));
                }
                match built_in_result(name) {
                    Some(result @ ("int" | "string" | "bool" | "float" | "array")) => Type::opaque(result),
                    Some("true" | "false") => Type::opaque("bool"),
                    _ => Type::opaque(UNTYPED),
                }
            }
        })
    }
}

pub fn is_described_function(name: &str) -> bool {
    functions::find(name).is_some()
}

pub(crate) fn has_distinct_texts(array: &Type) -> bool {
    array.kind == Kind::Array && array.element.as_ref().is_none_or(|element| element.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Null, Kind::Never]))
}

pub fn item_callback(callback: &Rc<Function>, item: Type, environment: &Rc<Environment>) -> Rc<Environment> {
    let parameters = HashMap::from([(callback.parameters[0].name.clone(), item)]);

    Environment::new(&environment.class, environment.scope.clone(), callback.clone(), parameters, Some(environment.clone()))
}

pub(super) fn callback_position(name: &str, count: usize) -> Option<usize> {
    match name {
        "call_user_func" | "call_user_func_array" | "forward_static_call" | "forward_static_call_array" | "array_map" | "register_shutdown_function" => Some(0),
        "array_filter"
        | "array_reduce"
        | "array_walk"
        | "array_walk_recursive"
        | "usort"
        | "uasort"
        | "uksort"
        | "preg_replace_callback"
        | "iterator_apply" => Some(1),
        "array_find" | "array_find_key" | "array_any" | "array_all" => Some(1),
        "array_udiff" | "array_udiff_assoc" | "array_udiff_uassoc" | "array_diff_ukey" | "array_diff_uassoc" => Some(count.saturating_sub(1)),
        "array_uintersect" | "array_uintersect_assoc" | "array_uintersect_uassoc" | "array_intersect_ukey" | "array_intersect_uassoc" => {
            Some(count.saturating_sub(1))
        }
        _ => None,
    }
}

fn is_built_in_callback(callback: &Expr) -> bool {
    match &callback.node {
        Node::Null => true,
        Node::String(name) => is_built_in_function(name) && callback_position(name, 0).is_none(),
        _ => false,
    }
}
