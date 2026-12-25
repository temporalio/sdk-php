use super::bind::{argument, bind, variadic};
use super::declared::{check_type, declared_class};
use super::environment::Environment;
use super::kind::Kind;
use super::shape::{Type, settled};
use super::syntax::{expressions, statements};
use super::{ACTIVITY_PROXY, CHILD_PROXY, Types, UNTYPED};
use crate::ast::{Argument, At, Expr, Function, Hint, Kind as StatementKind, Node, Parameter, Shape, Statement};
use crate::callable_value::is_optional_callable;
use crate::compiler::CONSTRUCTOR;
use crate::error::Result;
use std::collections::HashMap;
use std::rc::Rc;

impl<'a> Types<'a> {
    pub fn call(&self, class: &str, method: &Rc<Function>, arguments: &[Argument], caller: &Rc<Environment>) -> Result<Rc<Environment>> {
        let is_recursive = self.active.borrow().contains(&call_key(class, method));
        let arguments = &self.with_closures(&method.scope, method, arguments, caller)?;
        let bound = bind(&method.parameters, arguments).unwrap_or_default();
        let mut parameters = HashMap::new();
        for (position, parameter) in method.parameters.iter().enumerate() {
            let declared = self.declared(parameter.hint.as_ref())?;
            if parameter.variadic && self.has_unknown_rest(arguments, position, caller)? {
                parameters.insert(parameter.name.clone(), Type::opaque("array"));
                continue;
            }
            if parameter.variadic {
                let mut passed = vec![];
                for value in arguments.iter().skip(position).filter(|argument| argument.name.is_none()).map(|argument| &argument.value) {
                    let kind = match &value.node {
                        _ if is_recursive => declared.clone(),
                        Node::Unpack(list) => self.of(list, caller)?.element_or_mixed(),
                        _ => self.of(value, caller)?,
                    };
                    check_type(&declared, &kind, &value.at)?;
                    passed.push(kind);
                }
                parameters.insert(parameter.name.clone(), variadic(declared, passed));
                continue;
            }
            if let Some(value) = bound.get(position).copied().flatten().map(|index| &arguments[index].value) {
                let passed = if is_recursive { declared.clone() } else { self.given(value, caller)? };
                check_type(&declared, &passed, &value.at)?;
                if declared.kind == Kind::Closure && !passed.closures.is_empty() {
                    self.learn_parameter(method, parameter, passed.clone())?;
                }
                let is_refined = declared.is(&[Kind::Mixed, Kind::Array, Kind::Promise, Kind::Closure]) || passed.is_opaque();
                let class = if is_recursive || passed.kind != Kind::String { None } else { self.class_text(value, caller).ok() };
                let kind = match class {
                    Some(class) => Type::of_class(Kind::String, class),
                    None if is_refined => passed,
                    None => declared,
                };
                parameters.insert(parameter.name.clone(), self.with_passed_options(kind, value, caller));
            } else if matches!(parameter.default.as_ref().map(|default| &default.node), Some(Node::Null)) {
                parameters.insert(parameter.name.clone(), Kind::Null.into());
            }
        }

        let environment = Environment::new(class, method.scope.clone(), method.clone(), parameters, None);
        environment.input.replace(caller.input.borrow().clone());

        Ok(environment)
    }

    pub fn returned(&self, environment: &Rc<Environment>) -> Result<Type> {
        let (result, _) = self.guarded(format!("return {:p}", Rc::as_ptr(environment)), || {
            let mut result = Type::from(Kind::Never);
            for statement in self.live(&environment.function.body, environment)? {
                if let StatementKind::Return(value) = &statement.kind {
                    let returned = value.as_ref().map_or_else(|| Ok(Kind::Null.into()), |value| self.of(value, environment))?;
                    result = result.join(returned);
                }
            }
            let is_arrow = environment.function.shape == Shape::Arrow;

            Ok(if result.kind == Kind::Never && !is_arrow { Kind::Null.into() } else { result })
        })?;

        Ok(result)
    }

    pub(super) fn guarded(&self, key: String, resolve: impl FnOnce() -> Result<Type>) -> Result<(Type, bool)> {
        if !self.active.borrow_mut().insert(key.clone()) {
            return Ok((self.cycles.assumed(&key), false));
        }
        let result = resolve();
        self.active.borrow_mut().remove(&key);

        Ok((result?, self.active.borrow().is_empty()))
    }

    pub(super) fn passed(&self, parameter: &Parameter, position: usize, environment: &Rc<Environment>) -> Result<Type> {
        let function = &environment.function;
        if let Some(unknown) = self.unknown.borrow().get(&parameter_key(function, parameter)) {
            return Ok(if is_optional_callable(parameter) { unknown.clone().or_null() } else { unknown.clone() });
        }
        if let (Some(array), Some(parent)) = (&parameter.element_of, &environment.parent) {
            let array = self.of(array, parent)?;
            return Ok(if array.kind == Kind::Opaque && self.is_data(&array)? { Type::opaque(UNTYPED) } else { array.element_or_mixed() });
        }
        if function.reference.is_some() && parameter.variadic {
            return Ok(Type::list(None));
        }
        let declared = match function.shape {
            Shape::Method => self.parameter(parameter)?.with_unknown_elements(),
            _ => self.parameter(parameter)?,
        };
        if is_optional_callable(parameter) && function.name == CONSTRUCTOR {
            return Ok(Kind::Null.into());
        }
        if declared.kind != Kind::Closure || parameter.variadic || function.is_public || function.shape != Shape::Method {
            return Ok(declared);
        }
        let class = &environment.class;
        let key = format!("passed {class} {}::{}${}", function.scope, function.name, parameter.name);
        let (result, _) = self.guarded(key, || {
            let mut result = Type::from(Kind::Never);
            for method in self.project.methods(class)? {
                let caller = Environment::new(class, method.scope.clone(), method.clone(), HashMap::new(), None);
                result = result.join(self.passed_in(&method.body, &caller, function, parameter, position)?);
            }
            Ok(if result.closures.is_empty() { declared.clone() } else { result })
        })?;

        Ok(if result.kind == Kind::Never { declared } else { result })
    }

    fn passed_in(&self, body: &[Statement], caller: &Rc<Environment>, function: &Function, parameter: &Parameter, position: usize) -> Result<Type> {
        let mut result = Type::from(Kind::Never);
        for statement in statements(body) {
            for expression in expressions(statement) {
                let (name, arguments) = match &expression.node {
                    Node::Closure(inner) => {
                        result = result.join(self.passed_in(&inner.body, &caller.child(inner), function, parameter, position)?);
                        continue;
                    }
                    Node::MethodReference { name, .. } if name.eq_ignore_ascii_case(&function.name) => return Ok(Kind::Closure.into()),
                    Node::Method { owner, name, arguments } if matches!(&owner.node, Node::Variable(this) if this == "this") => (name, arguments),
                    Node::StaticMethod { class, name, arguments } if matches!(class.as_str(), "self" | "static") => (name, arguments),
                    _ => continue,
                };
                if !name.eq_ignore_ascii_case(&function.name) {
                    continue;
                }
                result = match argument(&self.with_closures(&caller.scope, function, arguments, caller)?, position, &parameter.name) {
                    Some(value) => result.join(self.of(value, caller)?),
                    None => result.join(Kind::Closure.into()),
                };
            }
        }

        Ok(result)
    }

    pub(super) fn parameter(&self, parameter: &Parameter) -> Result<Type> {
        let declared = self.declared(parameter.hint.as_ref())?;

        Ok(if parameter.variadic { Type::list(Some(declared)) } else { declared })
    }

    pub(super) fn user_method(&self, at: &At, class: &str, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<Type> {
        self.method_result(class, class, &self.project.called_method(at, &environment.scope, class, name)?, arguments, environment)
    }

    pub(super) fn method_result(
        &self,
        source: &str,
        class: &str,
        method: &Rc<Function>,
        arguments: &[Argument],
        environment: &Rc<Environment>,
    ) -> Result<Type> {
        if !self.project.is_own(source) {
            if let Some(stub) = self.documented_stub(method, arguments, environment)? {
                return Ok(stub);
            }
            if matches!(&method.doc_result, Some(Hint::Generic(proxy, _)) if [ACTIVITY_PROXY, CHILD_PROXY].contains(&proxy.as_str())) {
                return Ok(declared_class(method.result.as_ref(), class));
            }
        }
        let called = self.call(class, method, arguments, environment)?;
        let (returned, _) = self.guarded(call_key(class, method), || self.returned(&called))?;
        if method.is_generator() {
            return Ok(Type::containing(Kind::Generator, Some(returned)));
        }
        let declared = self.declared(method.result.as_ref())?;
        if !returned.is_static()
            && let Some(stub) = method.doc_result.as_ref().map(|doc| self.stub(doc, &HashMap::new())).transpose()?.flatten()
        {
            return Ok(stub);
        }

        Ok(match declared.kind {
            Kind::Int | Kind::String | Kind::Bool | Kind::Object | Kind::Enum if returned.is_opaque() => Type::unknown(&declared),
            _ if declared.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Null, Kind::Object, Kind::Enum]) => declared,
            _ => returned,
        })
    }

    pub fn result(&self, callback: Option<&Expr>, environment: &Rc<Environment>) -> Result<Type> {
        let callback = callback.map(|callback| self.of(callback, environment)).transpose()?;

        Ok(match callback.as_ref().and_then(Type::closure) {
            Some(closure) => settled(self.returned(closure)?),
            None => Kind::Mixed.into(),
        })
    }

    pub fn returned_value(&self, closure: &Rc<Environment>) -> Result<Type> {
        Ok(settled(self.returned(closure)?))
    }
}

pub(super) fn call_key(class: &str, method: &Rc<Function>) -> String {
    format!("call {:p} {class}", Rc::as_ptr(method))
}

pub(super) fn parameter_key(function: &Function, parameter: &Parameter) -> String {
    format!("parameter {:p}${}", std::ptr::from_ref(function), parameter.name)
}
