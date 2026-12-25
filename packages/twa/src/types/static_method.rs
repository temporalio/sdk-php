use super::data::settled_item;
use super::environment::Environment;
use super::kind::Kind;
use super::shape::{Type, settled};
use super::syntax::constant;
use super::{PROMISE, TIME_CLASSES, Types, UNTYPED, WORKFLOW};
use crate::api::{self, facade};
use crate::ast::{Argument, At, Class, ClassKind, Expr, Function, Item, Node, Shape};
use crate::error::{Error, Result};
use crate::format::count_of_values;
use crate::library::LIBRARY;
use crate::php::is_php_data;
use crate::prelude::CALLABLE;
use std::rc::Rc;

impl<'a> Types<'a> {
    pub(super) fn static_method(&self, at: &At, class: &str, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        if let Some(cases) = self.enum_cases(at, class, name, environment)? {
            return self.of(&cases, environment);
        }
        if let (Some(found), Some(argument)) = (self.enum_lookup(class, name, environment)?, arguments.first()) {
            let case = Type::of_class(Kind::Enum, &found.name);
            let case = if self.of(&argument.value, environment)?.is_opaque() { Type::unknown(&case) } else { case };
            return Ok(if name.eq_ignore_ascii_case("tryFrom") { case.or_null() } else { case });
        }
        if (class, name) == ("DateInterval", "createFromDateString") {
            return Ok(Type::opaque(class));
        }
        if class == LIBRARY
            && let Some(unknown) = self.unknown_array(name, arguments, environment)?
        {
            return Ok(unknown);
        }
        let argument = arguments.first().map(|argument| &argument.value);
        match class {
            PROMISE => {
                let values = argument.map_or_else(|| Ok(Kind::Mixed.into()), |argument| self.of(argument, environment))?;
                let started = values.element.as_ref().filter(|element| element.kind == Kind::Promise).and_then(|element| element.class.clone());
                let element = settled_item(&values);
                Ok(match name {
                    "all" | "some" => Type::promise(Type::list(Some(element))),
                    "any" | "race" => Type { class: started, ..Type::promise(element) },
                    "resolve" if values.is(&[Kind::Promise, Kind::Scope]) && !values.nullable => values,
                    "resolve" => Type::promise(settled(values)),
                    "reject" => Kind::Promise.into(),
                    "map" => api::promises::map_type(self, arguments, environment)?,
                    "reduce" => api::promises::reduce_type(self, arguments, environment)?,
                    _ => return Err(Error::at(at, format!("Unsupported call Promise::{name}()"))),
                })
            }
            WORKFLOW => self.workflow_method(at, name, arguments, environment),
            _ if is_relative(class) || self.project.is_a(&environment.class, class)? || self.project.is_own(class) => {
                let source = self.static_class(class, environment)?;
                let method = self.project.static_method(at, &environment.scope, &source, name)?;
                self.method_result(&source, &self.late_class(class, &method, environment)?, &method, arguments, environment)
            }
            _ if is_php_data(class) && !TIME_CLASSES.contains(&class) || self.project.has_no_source(class)? => Ok(Type::opaque(UNTYPED)),
            _ => self.declared_result_class(class, name, arguments, environment),
        }
    }

    pub(super) fn workflow_method(&self, at: &At, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        match facade::method(name) {
            Some(method) => (method.result)(self, &api::Call { at, name, arguments }, environment),
            None => Err(Error::at(at, format!("Unsupported call Workflow::{name}()"))),
        }
    }

    pub fn enum_cases(&self, at: &At, class: &str, name: &str, environment: &Rc<Environment>) -> Result<Option<Expr>> {
        if !name.eq_ignore_ascii_case("cases") {
            return Ok(None);
        }
        let class = self.static_class(class, environment)?;
        let Some(found) = self.project.find(&class)?.filter(|found| found.kind == ClassKind::Enum) else { return Ok(None) };
        let case = |name: &str| Expr { at: at.clone(), node: Node::ClassConstant { class: class.clone(), name: name.into() } };
        let cases = found.constants.iter().filter(|constant| constant.is_case);

        Ok(Some(Expr { at: at.clone(), node: Node::Array(cases.map(|constant| Some(Item { key: None, value: case(&constant.name) })).collect()) }))
    }

    pub fn count_of_format_values(&self, arguments: &[Argument], environment: &Rc<Environment>) -> Option<usize> {
        let format = constant(&arguments.first()?.value, &environment.function);
        let text = self.project.text(format, environment.constant_scope(format)).ok()?;

        count_of_values(&text)
    }

    pub fn enum_lookup(&self, class: &str, name: &str, environment: &Rc<Environment>) -> Result<Option<Rc<Class>>> {
        if !["from", "tryfrom"].contains(&name.to_ascii_lowercase().as_str()) {
            return Ok(None);
        }
        let found = self.project.find(&self.static_class(class, environment)?)?;

        Ok(found.filter(|found| found.kind == ClassKind::Enum && found.constants.iter().any(|constant| constant.is_case && constant.value.is_some())))
    }

    pub fn static_class(&self, class: &str, environment: &Rc<Environment>) -> Result<String> {
        Ok(match class {
            "self" => environment.scope.clone(),
            "static" => environment.class.clone(),
            "parent" => self.project.parent(&environment.scope)?,
            _ => class.to_string(),
        })
    }

    pub fn class_text(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<String> {
        if let Some(class) = self.returned_class(expression, environment)? {
            return Ok(class);
        }
        let expression = constant(expression, &environment.function);
        let text = self.project.text(expression, environment.constant_scope(expression));
        if text.is_err()
            && let Node::Variable(_) = expression.node
            && let Type { kind: Kind::String, class: Some(class), .. } = self.of(expression, environment)?
        {
            return Ok(class);
        }

        text
    }

    pub fn late_class(&self, class: &str, method: &Function, environment: &Rc<Environment>) -> Result<String> {
        let keeps_class = match class {
            _ if environment.function.name == CALLABLE && environment.function.shape == Shape::Arrow => {
                let is_related = self.project.is_a(&environment.scope, &self.static_class(class, environment)?)?;
                is_related && !environment.lineage().any(|environment| environment.function.is_static)
            }
            "self" | "parent" | "static" => true,
            named => !method.is_static && self.project.is_a(&environment.class, named)?,
        };

        if keeps_class { Ok(environment.class.clone()) } else { self.static_class(class, environment) }
    }

    pub(crate) fn resolved_method(&self, class: &str, name: &str, environment: &Rc<Environment>) -> Result<Option<Rc<Function>>> {
        let source = self.static_class(class, environment)?;

        Ok(self.project.private_method(&environment.scope, &source, name)?.or(self.project.method(&source, name)?))
    }
}

pub fn is_relative(class: &str) -> bool {
    ["self", "static", "parent"].contains(&class)
}

pub fn await_result() -> Type {
    Type::from(Kind::Bool).or_null()
}
