use super::bind::argument;
use super::environment::Environment;
use super::kind::Kind;
use super::method::operation;
use super::shape::Type;
use super::{
    ACTIVITY_PROXY, CHILD_PROXY, ENCODED_VALUES, HEADER, NEXUS_HANDLE, SCOPE, STANDARD_OBJECT, TIME_CLASSES, Types, UNTYPED, VALUES, VALUES_INTERFACE,
};
use crate::ast::{Argument, At, ClassKind, Expr, Hint, Node};
use crate::error::{Error, Result};
use crate::operation_names::{self};
use crate::php::is_php_data;
use crate::project::NOT_CONSTANT;
use crate::types::learn::RESULT_OF;
use crate::unknown_data::is_unknown;
use crate::unknown_data::unknown_items;
use crate::unknown_data::unknown_text;
use serde_json::Value;
use std::collections::HashMap;
use std::rc::Rc;

const LOGGER: &str = "Psr\\Log\\LoggerInterface";
pub const NEXUS_PROXY: &str = "Temporal\\Internal\\Workflow\\NexusServiceProxy";

impl<'a> Types<'a> {
    pub fn named(&self, name: &str) -> Result<Type> {
        Ok(match name {
            "int" => Kind::Int.into(),
            "float" => Type::of_class(Kind::Mixed, "float"),
            "string" => Kind::String.into(),
            "bool" => Kind::Bool.into(),
            "true" | "false" => Type::of_class(Kind::Bool, name),
            "void" | "null" => Kind::Null.into(),
            "array" | "iterable" => Type::list(None),
            "callable" | "Closure" => Kind::Closure.into(),
            VALUES_INTERFACE | ENCODED_VALUES => Type::opaque(name),
            ACTIVITY_PROXY | CHILD_PROXY | NEXUS_PROXY | NEXUS_HANDLE => Kind::Mixed.into(),
            _ if self.project.is_a(name, LOGGER)? && !self.project.is_own(name) => Kind::Logger.into(),
            _ if self.project.is_throwable(name)? => Type::of_class(Kind::Throwable, name),
            _ if self.project.is_a(name, SCOPE)? => Kind::Scope.into(),
            _ => match self.project.find(name)?.map(|class| class.kind) {
                Some(ClassKind::Enum) => Type::of_class(Kind::Enum, name),
                Some(ClassKind::Class) => Type::of_class(Kind::Object, name),
                _ => Kind::Mixed.into(),
            },
        })
    }

    pub fn declared(&self, hint: Option<&Hint>) -> Result<Type> {
        match hint {
            Some(Hint::Name(name)) => self.named(name),
            Some(Hint::Nullable(hint)) => {
                let result = self.declared(Some(hint))?;
                Ok(if result.kind == Kind::Null || result.kind == Kind::Mixed && result.class.is_none() { result } else { result.or_null() })
            }
            Some(Hint::Shape(fields)) => {
                Ok(Type::shape(fields.iter().map(|(key, hint)| Ok((key.clone(), self.declared(Some(hint))?))).collect::<Result<_>>()?))
            }
            _ => Ok(Kind::Mixed.into()),
        }
    }

    pub(super) fn declared_result_class(&self, class: &str, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        if TIME_CLASSES.contains(&class) {
            return Ok(match name.to_ascii_lowercase().as_str() {
                "format" => Type::opaque("string"),
                "gettimestamp" => Type::opaque("int"),
                "settimezone" | "modify" | "add" | "sub" | "settime" | "setdate" => Type::opaque("DateTimeImmutable"),
                _ => Kind::Opaque.into(),
            });
        }
        if is_php_data(class) {
            return Ok(Type::opaque(UNTYPED));
        }
        if class == HEADER && name == "getValue" {
            return Ok(Type::opaque(UNTYPED).or_null());
        }
        let Some(method) = self.project.method(class, name)? else {
            let lineage = self.project.lineage(class)?;
            let documented = lineage.iter().flat_map(|class| &class.doc_methods).find(|(method, _)| method.eq_ignore_ascii_case(name));
            return Ok(match documented {
                Some((_, hint)) => match self.stub(hint, &HashMap::new())? {
                    Some(stub) => stub,
                    None if matches!(hint, Hint::Name(name) if !VALUES.contains(&name.as_str())) => declared_class(Some(hint), class),
                    None => Kind::Opaque.into(),
                },
                None => Kind::Opaque.into(),
            });
        };
        if let Some(stub) = self.documented_stub(&method, arguments, environment)? {
            return Ok(stub);
        }
        let documented = method.doc_result.as_ref().filter(|hint| matches!(hint, Hint::Name(_)));

        Ok(match &method.result {
            Some(_) => declared_class(method.result.as_ref(), class),
            None => Type { hides_null: true, ..declared_class(documented, class) },
        })
    }

    pub(crate) fn refined(&self, name: &str, hint: Option<&Hint>) -> Result<Type> {
        let declared = self.declared(hint)?;
        Ok(match self.options.operation(&self.options.results, name) {
            Some(values) if values.iter().any(has_object) && decodes_objects(hint, &declared) => Type::of_class(Kind::Object, STANDARD_OBJECT),
            Some(values) if declared.is(&[Kind::Mixed, Kind::Array]) => values.iter().map(of_value).fold(Kind::Never.into(), Type::join),
            None if hint.is_none() => Type::opaque(UNTYPED).decoded(),
            None if !crate::model::has_value(self.project, name, &declared, self.options)? => {
                self.unvalued.borrow_mut().insert(name.into());
                match declared.is(&[Kind::Mixed, Kind::Generator]) && declared.class.is_none() {
                    true => Type::opaque(UNTYPED).decoded(),
                    false => Type::unknown(&declared).decoded(),
                }
            }
            None if self.unknown.borrow().contains_key(&format!("{RESULT_OF}{name}")) => unknown_text(&declared),
            None if declared.kind == Kind::Array && !self.takes_defaults() => {
                Type { nullable: declared.nullable, ..unknown_items(self, self.documented_results.borrow().get(name))? }
            }
            _ => declared,
        })
    }

    pub(crate) fn declared_result(&self, arguments: &[Argument], position: usize, environment: &Rc<Environment>) -> Result<Type> {
        match arguments.first() {
            Some(name) => self.result_of_each(&operation_names::of(self, &name.value, environment)?, arguments, position, environment),
            None => self.named_result("", arguments, position, environment),
        }
    }

    pub(super) fn named_result(&self, name: &str, arguments: &[Argument], position: usize, environment: &Rc<Environment>) -> Result<Type> {
        let declared =
            argument(arguments, position, "returnType").map(|value| self.project.text(value, environment.constant_scope(value))).transpose()?.map(Hint::Name);

        Ok(operation(name, self.refined(name, declared.as_ref())?))
    }

    pub fn results(&self, name: &str) -> &[Value] {
        self.options.operation(&self.options.results, name).map_or(&[], Vec::as_slice)
    }

    pub fn payload_type(&self, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        match argument(arguments, 1, "type") {
            None | Some(Expr { node: Node::Null, .. }) => Ok(Kind::Mixed.into()),
            Some(name) => self.named(&self.class_text(name, environment)?),
        }
    }
}

pub(super) fn declared_class(hint: Option<&Hint>, class: &str) -> Type {
    match hint {
        Some(Hint::Name(name)) if name == "self" || name == "static" => Type::opaque(class),
        Some(Hint::Name(name)) if name == "mixed" => Kind::Opaque.into(),
        Some(Hint::Name(name)) => Type::opaque(name.as_str()),
        Some(Hint::Nullable(hint)) => declared_class(Some(hint), class).or_null(),
        _ => Kind::Opaque.into(),
    }
}

pub fn check_type(declared: &Type, passed: &Type, at: &At) -> Result<()> {
    match mismatch(declared, passed) {
        Some(reason) => Err(Error::at(at, reason)),
        None => Ok(()),
    }
}

pub fn mismatch(declared: &Type, passed: &Type) -> Option<String> {
    const VALUES: [Kind; 4] = [Kind::Int, Kind::String, Kind::Bool, Kind::Array];
    let is_wrong = match passed.kind {
        Kind::Null => !declared.nullable && !declared.is(&[Kind::Null, Kind::Mixed]),
        _ => declared.kind != passed.kind && declared.kind != Kind::Mixed && passed.is(&VALUES),
    };

    is_wrong.then(|| format!("The type {} does not accept the type {}", declared.kind, passed.kind))
}

pub fn has_object(value: &Value) -> bool {
    match value {
        Value::Object(_) => true,
        Value::Array(items) => items.iter().any(has_object),
        _ => false,
    }
}

pub fn decodes_objects(hint: Option<&Hint>, declared: &Type) -> bool {
    let named = match hint {
        Some(Hint::Nullable(inner)) => Some(inner.as_ref()),
        other => other,
    };

    matches!(named, Some(Hint::Name(name)) if name == "iterable") || (declared.kind == Kind::Mixed && declared.class.is_none())
}

pub fn of_value(value: &Value) -> Type {
    fn list<'a>(items: impl Iterator<Item = &'a Value>) -> Type {
        Type::list(items.map(of_value).reduce(Type::join))
    }

    match value {
        Value::Null => Kind::Null.into(),
        Value::Bool(_) => Kind::Bool.into(),
        Value::Number(number) if number.is_f64() => Type::opaque("float"),
        Value::Number(_) => Kind::Int.into(),
        Value::String(_) => Kind::String.into(),
        Value::Array(items) => list(items.iter()),
        value if is_unknown(value) => Type::opaque(UNTYPED).decoded(),
        Value::Object(fields) => Type::shape(fields.iter().map(|(key, value)| (key.clone(), of_value(value))).collect()),
    }
}

pub(super) fn constant_type(value: Result<Value>) -> Result<Type> {
    match value {
        Err(Error::Unsupported { reason, .. }) if reason == NOT_CONSTANT => Ok(Type::opaque(UNTYPED)),
        value => Ok(of_value(&value?)),
    }
}
