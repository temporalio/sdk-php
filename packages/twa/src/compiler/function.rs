use super::reads::writes;
use super::{Compiler, NULL, OPAQUE, place, unsupported};
use crate::api::{self};
use crate::ast::{Argument, At, Expr, Node};
use crate::error::{Action, Error, Result};
use crate::format::Piece;
use crate::php::facts;
use crate::prelude::PRELUDE;
use crate::routine::Frame;
use crate::types::{Kind, NUMBER, Type, can_be_array, is_described_function, sums_integers};
use crate::{functions, tla};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn function(&mut self, name: &str, arguments: &[Argument], kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let call = api::Call { at, name, arguments };
        if self.types.chunks(name, arguments, &frame.environment)? {
            return self.user_method(PRELUDE, name, NULL.into(), arguments, frame, at);
        }
        if let (Some(read), [array]) = (self.types.key_read(name, arguments, &frame.environment)?, arguments) {
            return Ok(format!("{}({})", read.operator, self.expression(&array.value, frame)?));
        }
        if !facts(name).is_known() {
            let place = place(self.shown(at));
            let source = match self.project.has_conditional_function(name) {
                true => "has its source in an if statement, and the tool does not read it",
                false => "has no source in the project",
            };
            self.assume_no_error(
                format!(
                    "The function {name}() in {place} {source}. The model takes its result as unknown and assumes that it sends no command, changes no workflow state and raises no PHP error."
                ),
                format!("the call of {name}() in {place} raises no PHP error"),
            );
            return self.passed_to_unknown_code(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame);
        }
        if !is_described_function(name) {
            match arguments {
                [] => self.assume_unknown(&format!("the result of {name}()"), at),
                _ => self.assume_call(&format!("the function {name}()"), name, at),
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
            self.assume_accepted(name, at);
            let unknown = self.opaque(&[&counted.value], frame)?;
            return Ok(self.known_count(arguments, frame).unwrap_or(unknown));
        }
        self.check_argument_types(&call, kind, frame)?;
        match name {
            _ if kind.kind == Kind::Null => {
                self.values(arguments, frame)?;
                return Ok(NULL.into());
            }
            "random_int" => return Err(Error::refused(at, "Unsupported random_int() outside a side effect", &Action::Change("Workflow::sideEffect()"))),
            "is_null" if kind.is_opaque() => return Ok(format!("KnownIdentical({}, Null)", self.values(arguments, frame)?[0])),
            "array_shift" | "array_pop" => {
                let Some(array) = arguments.first() else { return unsupported(at, format_args!("arguments of {name}()")) };
                return self.take(&array.value, name == "array_shift", frame);
            }
            _ => {}
        }
        self.check_argument_forms(&call, frame)?;
        let values = self.values(arguments, frame)?;

        self.described_function(&call, &values, kind, frame)
    }

    fn check_argument_types(&mut self, call: &api::Call, kind: &Type, frame: &Rc<Frame>) -> Result<()> {
        let &api::Call { at, name, arguments } = call;
        let function = functions::find(name).unwrap_or(&functions::Function::PLAIN);
        let is_integer =
            |number: &Type| !number.nullable && (number.kind == Kind::Int || number.kind == Kind::Opaque && number.class.as_deref() == Some("int"));
        let is_known = arguments.iter().map(|argument| self.types.of(&argument.value, &frame.environment)).all(|kind| kind.is_ok_and(|kind| !kind.is_opaque()));
        for argument in arguments.iter().take(function.integers) {
            let number = self.types.of(&argument.value, &frame.environment)?;
            if matches!(name, "min" | "max") && number.is_plain() && kind.is_opaque() {
                if is_known {
                    self.assume_unknown(&format!("the value that {name}() gives"), at);
                }
                continue;
            }
            if !is_integer(&number) && !self.accepts_unknown(&number, name, &argument.value.at)? {
                return unsupported(&argument.value.at, format_args!("argument of {name}() that is not an integer"));
            }
        }
        for (_, argument) in arguments.iter().enumerate().filter(|(position, _)| functions::find(name).is_some() && function.takes_any != Some(*position)) {
            let value = self.types.of(&argument.value, &frame.environment)?;
            if value.kind == Kind::Opaque
                && matches!(value.class.as_deref(), None | Some("mixed" | NUMBER))
                && !self.accepts_unknown(&value, name, &argument.value.at)?
            {
                return unsupported(&argument.value.at, format_args!("argument of {name}() that the model does not know"));
            }
        }
        if function.converts_to_text {
            for argument in arguments {
                self.takes_unknown_text(&argument.value, frame)?;
            }
        }
        if let Some(argument) = function.array.and_then(|position| arguments.get(position)) {
            let array = self.types.of(&argument.value, &frame.environment)?;
            let fits = match array.kind {
                Kind::Throwable => name == "count",
                Kind::Array | Kind::Never => true,
                Kind::Opaque => kind.kind == Kind::Opaque && (!matches!(name, "array_shift" | "array_pop") || can_be_array(&array)),
                _ => false,
            };
            if !fits || array.nullable {
                return unsupported(&argument.value.at, format_args!("argument of {name}() that is not an array"));
            }
            if name == "array_sum" && !sums_integers(&array) {
                self.assume_unknown("the sum of values that can be other than integers", at);
            }
            if name == "array_unique" && kind.kind == Kind::Opaque {
                self.assume_unknown("the distinct values of the array", at);
            }
        }

        Ok(())
    }

    fn check_argument_forms(&mut self, call: &api::Call, frame: &Rc<Frame>) -> Result<()> {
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
        if name == "array_merge" {
            for argument in arguments {
                let merged = self.types.of(&argument.value, &frame.environment)?;
                if merged.nullable || !(merged.is(&[Kind::Array, Kind::Never]) || merged.kind == Kind::Opaque && merged.class.as_deref() == Some("array")) {
                    return unsupported(&argument.value.at, "value that is not an array in array_merge() or in array unpacking");
                }
            }
        }

        Ok(())
    }

    fn described_function(&mut self, call: &api::Call, values: &[String], kind: &Type, frame: &Rc<Frame>) -> Result<String> {
        let &api::Call { at, name, arguments } = call;
        let function = functions::find(name).unwrap_or(&functions::Function::PLAIN);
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
        let format = if name == "sprintf" { self.types.format(arguments, &frame.environment) } else { None };
        if name == "sprintf" && format.is_none() {
            self.assume_safe("the text of sprintf()", "the arguments fit the format", "the call of sprintf()", at);
        }
        if let Some(pieces) = &format
            && let positions = pieces.iter().filter_map(|piece| if let Piece::Value { position, .. } = piece { Some(position + 2) } else { None })
            && let required = positions.max().unwrap_or(1)
            && required > arguments.len()
        {
            let message = format!("{required} arguments are required, {} given", arguments.len());
            return self.raise("ArgumentCountError", tla::string(&message), frame, at);
        }
        if kind.is_opaque() && kind.kind != Kind::Array {
            return Ok(OPAQUE.into());
        }
        for argument in arguments.iter().take(function.texts) {
            let text = self.types.of(&argument.value, &frame.environment)?;
            if text.kind != Kind::String || text.nullable {
                return unsupported(&argument.value.at, format_args!("argument of {name}() that is not a string"));
            }
        }

        (function.translate)(self, call, values, frame)
    }
}
