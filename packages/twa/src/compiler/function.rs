use super::library_calls::accepts_any;
use super::reads::writes;
use super::{Compiler, NULL, OPAQUE, place, unsupported};
use crate::api;
use crate::ast::{Argument, At, Expr, Node};
use crate::error::{Action, Error, Result};
use crate::functions;
use crate::php::{Elements, facts};
use crate::routine::Frame;
use crate::types::Kind;
use crate::types::NUMBER;
use crate::types::Type;
use crate::types::can_be_array;
use crate::types::function::is_known_function;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn function(&mut self, name: &str, arguments: &[Argument], kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let call = api::Call { at, name, arguments };
        if let (Some(read), [array]) = (self.types.key_read(name, arguments, &frame.environment)?, arguments) {
            return Ok(format!("{}({})", read.operator, self.expression(&array.value, frame)?));
        }
        if !facts(name).is_known() {
            if self.project.has_conditional_function(name) {
                let place = place(self.shown(at));
                self.assume_no_error(
                    format!("The function {name}() in {place} has its source in an if statement, and the tool does not read it. The model takes its result as unknown and assumes that it sends no command, changes no workflow state and raises no PHP error."),
                    format!("the call of {name}() in {place} raises no PHP error"),
                );
            }
            return self.passed_to_unknown_code(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame);
        }
        if !is_known_function(name) {
            if arguments.is_empty() {
                self.assume_unknown(&format!("the result of {name}()"), at);
            }
            self.note_call(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)?;
        }
        if arguments.iter().any(|argument| matches!(argument.value.node, Node::Unpack(_))) {
            self.assume_array(arguments, frame)?;
            let operands: Vec<&Expr> = arguments
                .iter()
                .map(|argument| match &argument.value.node {
                    Node::Unpack(value) => &**value,
                    _ => &argument.value,
                })
                .collect();
            return self.passed_to_unknown_code(&operands, frame);
        }
        if let ("count", [counted]) = (name, arguments)
            && self.types.has_unknown_count(&self.types.of(&counted.value, &frame.environment)?)?
        {
            let unknown = self.opaque(&[&counted.value], frame)?;
            if !self.fits_the_arguments(name, arguments, frame)? {
                self.list_library_call(format!("{name}()"), at)?;
            }
            return Ok(self.known_count(arguments, frame).unwrap_or(unknown));
        }
        self.check_argument_types(&call, kind, frame)?;
        if let Some(takes) = facts(name).takes().filter(|_| kind.is_opaque()) {
            return self.safe_function(name, takes, arguments, frame, at);
        }
        let elements = facts(name).elements(arguments.len());
        self.check_array_argument(&call, elements, kind, frame)?;
        match name {
            _ if kind.kind == Kind::Null => {
                self.values(arguments, frame)?;
                return Ok(NULL.into());
            }
            "random_int" => return Err(Error::refused(at, "Unsupported random_int() outside a side effect", &Action::Change("Workflow::sideEffect()"))),
            "is_null" if kind.is_opaque() => return Ok(format!("KnownIdentical({}, Null)", self.values(arguments, frame)?[0])),
            _ if let Some(elements) = elements.filter(|elements| elements.changes_the_argument()) => {
                let Some(array) = arguments.first() else { return unsupported(at, format_args!("arguments of {name}()")) };
                return self.take(&array.value, elements, frame);
            }
            _ => {}
        }
        self.check_argument_forms(&call, elements, frame)?;
        let values = self.values(arguments, frame)?;

        self.known_function(&call, &values, elements, kind, frame)
    }

    fn check_argument_types(&mut self, call: &api::Call, kind: &Type, frame: &Rc<Frame>) -> Result<()> {
        let &api::Call { at, name, arguments } = call;
        let is_integer =
            |number: &Type| !number.nullable && (number.kind == Kind::Int || number.kind == Kind::Opaque && number.class.as_deref() == Some("int"));
        let is_known = arguments.iter().map(|argument| self.types.of(&argument.value, &frame.environment)).all(|kind| kind.is_ok_and(|kind| !kind.is_opaque()));
        for argument in arguments.iter().take(functions::find(name).map_or(0, |function| function.integers)) {
            let number = self.types.of(&argument.value, &frame.environment)?;
            if matches!(name, "min" | "max") && number.is_plain() && kind.is_opaque() {
                if is_known {
                    self.assume_unknown(&format!("the value that {name}() gives"), at);
                }
                continue;
            }
            if !is_integer(&number) && !self.types.is_unknown_data(&number)? {
                return unsupported(&argument.value.at, format_args!("argument of {name}() that is not an integer"));
            }
        }
        for (_, argument) in arguments.iter().enumerate().filter(|(position, _)| is_known_function(name) && !accepts_any(name, *position)) {
            let value = self.types.of(&argument.value, &frame.environment)?;
            if value.kind == Kind::Opaque && matches!(value.class.as_deref(), None | Some("mixed" | NUMBER)) && !self.types.is_unknown_data(&value)? {
                return unsupported(&argument.value.at, format_args!("argument of {name}() that the model does not know"));
            }
        }

        Ok(())
    }

    fn check_array_argument(&self, call: &api::Call, elements: Option<Elements>, kind: &Type, frame: &Rc<Frame>) -> Result<()> {
        let &api::Call { name, arguments, .. } = call;
        if let Some(argument) = arguments.first().filter(|_| name == "count" || elements.is_some_and(|elements| elements != Elements::Joined)) {
            let array = self.types.of(&argument.value, &frame.environment)?;
            let fits = match array.kind {
                Kind::Throwable => name == "count",
                Kind::Array | Kind::Never => true,
                Kind::Opaque => kind.kind == Kind::Opaque && (!elements.is_some_and(Elements::changes_the_argument) || can_be_array(&array)),
                _ => false,
            };
            if !fits || array.nullable {
                return unsupported(&argument.value.at, format_args!("argument of {name}() that is not an array"));
            }
        }

        Ok(())
    }

    fn check_argument_forms(&self, call: &api::Call, elements: Option<Elements>, frame: &Rc<Frame>) -> Result<()> {
        let &api::Call { name, arguments, .. } = call;
        if let Some(argument) = arguments.iter().find(|argument| argument.name.is_some()) {
            return unsupported(&argument.value.at, "named argument of a call");
        }
        for (index, argument) in arguments.iter().enumerate() {
            if let Node::Variable(variable) = &argument.value.node
                && let Some(later) = arguments[index + 1..].iter().find(|later| writes(&later.value, variable))
            {
                return unsupported(&later.value.at, format_args!("change of ${variable} in a later argument of {name}()"));
            }
        }
        if elements == Some(Elements::Joined) {
            for argument in arguments {
                let merged = self.types.of(&argument.value, &frame.environment)?;
                if merged.nullable || !(merged.is(&[Kind::Array, Kind::Never]) || merged.kind == Kind::Opaque && merged.class.as_deref() == Some("array")) {
                    return unsupported(&argument.value.at, "value that is not an array in array_merge() or in array unpacking");
                }
            }
        }

        Ok(())
    }

    fn known_function(&mut self, call: &api::Call, values: &[String], elements: Option<Elements>, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
        let &api::Call { at, name, arguments } = call;
        if let ("intdiv", [dividend, divisor]) = (name, values) {
            if kind.is_opaque() {
                let constant =
                    self.project.evaluate(&arguments[1].value, frame.environment.constant_scope(&arguments[1].value)).ok().and_then(|value| value.as_i64());
                return match constant {
                    Some(0) | None => unsupported(at, "divisor of intdiv() that the model does not know"),
                    Some(_) => Ok(OPAQUE.into()),
                };
            }
            return self.intdiv(dividend, divisor, frame, at);
        }
        if kind.is_opaque() && kind.kind != Kind::Array {
            return Ok(OPAQUE.into());
        }
        if let (Some(elements), [first, rest @ ..]) = (elements, values) {
            let operator = elements.operator();
            return Ok(match elements {
                Elements::Joined => rest.iter().fold(format!("Renumbered({first})"), |joined, array| format!("{operator}({joined}, {array})")),
                _ => format!("{operator}({first})"),
            });
        }

        (functions::find(name).unwrap_or(&functions::Function::PLAIN).translate)(self, call, values, frame)
    }
}
