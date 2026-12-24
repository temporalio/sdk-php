use super::routine::Initialization;
use super::{CONSTRUCTOR, Compiler, VALIDATOR, unsupported};
use crate::ast::Function;
use crate::error::{Action, Error, Result};
use crate::project::is_dynamic_start;
use crate::routine::{Frame, Link};
use crate::tla;
use crate::types::{Environment, Input, Kind, Type, check_type, decodes_objects, has_object, mismatch, of_value, variadic};
use serde_json::Value;
use std::collections::HashMap;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub fn workflow(&mut self, class: &str, handler: &str, arguments: &[Value]) -> Result<String> {
        let method = self.project.start_method(class)?.ok_or_else(|| missing_method(class, handler))?;
        self.main = Some(method.clone());
        self.workflow = class.into();
        self.callers.insert(class.into());
        let environment = self.entry_environment(class, &method, arguments)?;
        let input = match self.gets_input(&method) {
            true => Input { kind: "workflow", values: self.start_values(arguments) },
            false => received("workflow", &method, arguments),
        };
        environment.input.replace(Some(Rc::new(input)));
        let scope = environment.scope.clone();
        let initialization = Initialization { class, handler: &method, arguments, constructs: true, swallows: false, wraps: true };
        let routine = self.routine(environment, None, true, false, Some(&initialization))?;

        Ok(format!("{routine}({})", self.entry_arguments(&scope, &method, arguments)?))
    }

    pub fn handler(&mut self, class: &str, name: &str, arguments: &[Value], kind: &'static str) -> Result<String> {
        let method = self.entry_method(class, name)?;
        let environment = self.entry_environment(class, &method, arguments)?;
        environment.input.replace(Some(Rc::new(received(kind, &method, arguments))));
        let scope = environment.scope.clone();
        let initialization = Initialization { class, handler: &method, arguments, constructs: false, swallows: kind != VALIDATOR, wraps: true };
        let routine = self.routine(environment, None, true, false, Some(&initialization))?;

        Ok(format!("{routine}({})", self.entry_arguments(&scope, &method, arguments)?))
    }

    pub fn validator(&mut self, class: &str, name: &str, arguments: &[Value]) -> Result<String> {
        let method = self.entry_method(class, name)?;
        for parameter in &method.parameters {
            if self.types.declared(parameter.hint.as_ref())?.kind == Kind::Object {
                return unsupported(&parameter.at, "object argument of an update validator");
            }
        }

        self.handler(class, name, arguments, VALIDATOR)
    }

    pub fn query(&mut self, class: &str, name: &str, method: &str, arguments: &[Value]) -> Result<String> {
        let method = self.entry_method(class, method)?;
        for parameter in &method.parameters {
            if self.types.declared(parameter.hint.as_ref())?.kind == Kind::Object {
                return unsupported(&parameter.at, "object argument of a query");
            }
        }
        let environment = self.entry_environment(class, &method, arguments)?;
        environment.input.replace(Some(Rc::new(received("query", &method, arguments))));
        let frame = Frame::new(environment.clone(), 0, Link::None, None);
        let parameters = method.parameters.iter().map(|parameter| parameter.name.clone());
        frame.bindings.borrow_mut().extend(parameters.zip(self.entry_values(&environment.scope, &method, arguments)?));

        self.query_value(name, frame)
    }

    pub fn check_arrays(&self) -> Result<()> {
        match &self.shortened {
            Some(at) if self.pushed => unsupported(at, "unset of an array element in a workflow that also adds array values without a key"),
            _ => Ok(()),
        }
    }

    pub(super) fn entry_method(&self, class: &str, name: &str) -> Result<Rc<Function>> {
        self.project.method(class, name)?.ok_or_else(|| missing_method(class, name))
    }

    pub(super) fn entry_environment(&self, class: &str, method: &Rc<Function>, arguments: &[Value]) -> Result<Rc<Environment>> {
        let parameters = self.entry_parameters(method, arguments)?;

        Ok(Environment::new(class, self.project.scope(class, method)?, method.clone(), parameters, None))
    }

    fn entry_arguments(&mut self, scope: &str, method: &Function, arguments: &[Value]) -> Result<String> {
        let values = ["0".to_string()].into_iter().chain(self.entry_values(scope, method, arguments)?);

        Ok(values.collect::<Vec<_>>().join(", "))
    }

    pub(super) fn query_value(&mut self, name: &str, frame: Frame) -> Result<String> {
        let environment = frame.environment.clone();
        let method = environment.function.clone();
        let outer = (self.block.take(), std::mem::replace(&mut self.pure, true), self.guesses.replace(vec![]));
        let value = self.pure_body(&method.body, &[], &Rc::new(frame));
        let guesses = self.guesses.take().unwrap_or_default();
        (self.block, self.pure, self.guesses) = outer;
        let value = value.map_err(|error| match error {
            Error::Unsupported { reason, file, line, action } if reason == "Unsupported effect in a condition" => {
                let reason = format!("The query {name} has an effect, for example a command, a yield or a write to a property");
                Error::Unsupported { reason, file, line, action }
            }
            other => other,
        })?;
        let kind = self.types.returned(&environment)?;
        let hidden = self.types.hidden_object.get();
        let shown = self.export(value, &kind, &method.at);
        self.types.hidden_object.set(hidden);

        shown.map(|value| agreed("Agreed", value, guesses.len(), &tla::sequence(guesses.iter().map(|_| "BOOLEAN".into()))))
    }

    fn start_values(&self, arguments: &[Value]) -> Option<Rc<Vec<Value>>> {
        (!self.types.options.arguments_omitted).then(|| Rc::new(arguments.to_vec()))
    }

    pub(super) fn gets_input(&self, method: &Function) -> bool {
        is_dynamic_start(method) || method.name == CONSTRUCTOR && self.main.as_ref().is_some_and(|main| is_dynamic_start(main))
    }

    pub(super) fn entry_parameters(&self, method: &Function, arguments: &[Value]) -> Result<HashMap<String, Type>> {
        if self.gets_input(method) {
            let input = Type::input(self.start_values(arguments));
            return Ok(method.parameters.iter().map(|parameter| (parameter.name.clone(), input.clone())).collect());
        }
        let mut parameters = HashMap::new();
        for (position, parameter) in method.parameters.iter().enumerate() {
            let declared = self.types.declared(parameter.hint.as_ref())?;
            if declared.is_input() {
                return unsupported(&parameter.at, "parameter that takes all values in a handler that is not dynamic");
            }
            if declared.is(&[Kind::Object, Kind::Enum]) && parameter.variadic {
                return unsupported(&parameter.at, "object argument of a handler");
            }
            let given = if parameter.variadic { arguments.get(position..).unwrap_or_default() } else { arguments.get(position..=position).unwrap_or_default() };
            if given.iter().any(has_object) && decodes_objects(parameter.hint.as_ref(), &declared) {
                let reason = format!("Unsupported argument ${} that the SDK gives as an object of the class stdClass", parameter.name);
                return Err(Error::refused(&parameter.at, reason, &Action::Do("Declare the parameter type array, so that the SDK gives an array")));
            }
            if given.iter().any(Value::is_f64) && declared.kind != Kind::Mixed {
                return Err(Error::at(&parameter.at, format!("The type {} does not accept the type float", declared.kind)));
            }
            if parameter.variadic {
                for (index, value) in given.iter().enumerate() {
                    if let Some(reason) = mismatch(&declared, &of_value(value)) {
                        return Err(Error::at(&parameter.at, format!("{reason} at position {} of the arguments", position + index + 1)));
                    }
                }
                parameters.insert(parameter.name.clone(), variadic(declared, given.iter().map(of_value).collect()));
                continue;
            }
            if let Some(value) = arguments.get(position).filter(|_| !declared.is(&[Kind::Object, Kind::Enum])) {
                check_type(&declared, &of_value(value), &parameter.at)?;
            }
            if arguments.get(position).is_none() && self.default_of(parameter).is_none() {
                parameters.insert(parameter.name.clone(), Type::unknown(&declared).decoded());
                continue;
            }
            let value = arguments.get(position).filter(|value| declared.is(&[Kind::Mixed, Kind::Array]) && declared.class.is_none() || value.is_f64());
            parameters.insert(parameter.name.clone(), value.map_or(declared, of_value));
        }

        Ok(parameters)
    }
}

pub(super) fn agreed(operator: &str, value: String, guesses: usize, given: &str) -> String {
    if guesses == 0 { value } else { format!("{operator}(LAMBDA guess : {value}, {given})") }
}

pub(super) fn received(kind: &'static str, handler: &Function, arguments: &[Value]) -> Input {
    let needed = handler.parameters.iter().filter(|parameter| parameter.default.is_none() && !parameter.variadic).count();

    Input { kind, values: (arguments.len() >= needed).then(|| Rc::new(arguments.to_vec())) }
}

fn missing_method(class: &str, name: &str) -> Error {
    Error::Project(format!("The method {class}::{name}() does not exist."))
}
