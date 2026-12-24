use super::Compiler;
use super::guesses::Question;
use crate::api;
use crate::ast::{Argument, At, Expr, Node, Operator};
use crate::error::{CANNOT_CHECK, Error, Result};
use crate::operation_names::{self, Names, SOME_OPERATION};
use crate::routine::Frame;
use crate::routine::Place;
use crate::tla;
use crate::types::argument;
use std::rc::Rc;

const KEPT_NAME: &str = "KnownName";

pub(crate) enum OperationName {
    Constant(String),
    Chosen(Choice),
}

pub(crate) struct Choice {
    place: Place,
    names: Names,
    expression: Expr,
}

type Start<'s, 'a> = &'s mut dyn FnMut(&mut Compiler<'a>, &str) -> Result<String>;

impl<'a> Compiler<'a> {
    pub(crate) fn operation_name(&mut self, arguments: &[Argument], label: &str, frame: &Rc<Frame>, at: &At) -> Result<OperationName> {
        let Some(expression) = argument(arguments, 0, label) else { return Err(Error::at(at, format!("The argument ${label} has no value"))) };
        if let Node::Property { owner, name, .. } = &expression.node
            && let Some(name) = api::info::type_name(self, &self.types.of(owner, &frame.environment)?, name)?
        {
            return Ok(OperationName::Constant(name));
        }
        let names = operation_names::of(self.types, expression, &frame.environment)?;
        if let Some(name) = names.constant() {
            return Ok(OperationName::Constant(name.into()));
        }
        let value = self.expression(expression, frame)?;

        self.chosen_name(value, names, expression, frame, at)
    }

    pub(crate) fn child_name(&mut self, stub: &str, workflow: &str, expression: &Expr, frame: &Rc<Frame>, at: &At) -> Result<OperationName> {
        if workflow != SOME_OPERATION {
            return Ok(OperationName::Constant(workflow.into()));
        }
        let names = operation_names::of_child(self.types, expression, &frame.environment);
        let value = self.child_type(stub);

        self.chosen_name(value, names, expression, frame, at)
    }

    pub(crate) fn child_names(&self, workflow: &str, stub: &Expr, frame: &Frame) -> Vec<String> {
        if workflow != SOME_OPERATION {
            return vec![workflow.into()];
        }

        operation_names::of_child(self.types, stub, &frame.environment).all().map(String::from).collect()
    }

    pub(crate) fn child_stub_name(&mut self, name: &Expr, frame: &Rc<Frame>) -> Result<String> {
        match operation_names::of(self.types, name, &frame.environment)?.constant() {
            Some(name) => Ok(tla::string(name)),
            None => self.expression(name, frame),
        }
    }

    pub(crate) fn child_type(&self, stub: &str) -> String {
        format!("{}.heap[{stub}].name", self.state())
    }

    fn chosen_name(&mut self, value: String, names: Names, expression: &Expr, frame: &Rc<Frame>, at: &At) -> Result<OperationName> {
        let place = self.slot(frame, "name");
        let known = names.known.iter().map(|name| tla::string(name));
        let value = if names.is_open { value } else { format!("{KEPT_NAME}({value}, {})", tla::set(known)) };
        self.store(&place, &value, at)?;

        Ok(OperationName::Chosen(Choice { place, names, expression: expression.clone() }))
    }

    pub(crate) fn kept_payload(&mut self, name: &OperationName, payload: String, frame: &Frame, at: &At) -> Result<String> {
        if matches!(name, OperationName::Constant(_)) {
            return Ok(payload);
        }
        let place = self.slot(frame, "args");
        self.store(&place, &payload, at)?;

        Ok(self.load(&place))
    }

    pub(crate) fn for_each_name(&mut self, name: &OperationName, frame: &Rc<Frame>, at: &At, start: Start<'_, 'a>) -> Result<String> {
        match name {
            OperationName::Constant(name) => {
                self.found_operations.add_constant(name);
                start(self, name)
            }
            OperationName::Chosen(choice) => {
                let names: Vec<&String> = choice.names.known.iter().collect();
                if names.len() > 1 || choice.names.is_open {
                    names.iter().for_each(|name| self.found_operations.add(name, super::place(at)));
                }
                self.start_one_of(choice, &names, frame, at, start)
            }
        }
    }

    fn start_one_of(&mut self, choice: &Choice, names: &[&String], frame: &Rc<Frame>, at: &At, start: Start<'_, 'a>) -> Result<String> {
        let [name, others @ ..] = names else { return self.start_unknown(at, start) };
        if others.is_empty() && !choice.names.is_open {
            return start(self, name);
        }
        let test = self.has_the_name(choice, name, frame, at)?;
        let (result, end) = self.open_choice(&test, &mut |compiler| start(compiler, name), frame, at)?;
        let value = self.start_one_of(choice, others, frame, at, start)?;

        self.close_choice(&result, &end, &value, at)
    }

    fn has_the_name(&mut self, choice: &Choice, name: &str, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let (value, name) = (self.load(&choice.place), tla::string(name));
        let text = format!("{} {} {name}", self.operand_text(&choice.expression), super::operators::symbol(Operator::Identical));
        let question = Question { text, parts: vec![&choice.expression], normal: Some(format!("KnownIdentical({value}, {name})")), lasts: true };

        self.guess(&question, frame, at)
    }

    fn start_unknown(&mut self, at: &At, start: Start<'_, 'a>) -> Result<String> {
        self.replay_errors.push(Error::refused(at, "The operation name is not constant", &CANNOT_CHECK));
        if self.types.takes_defaults() {
            let place = super::place(at);
            self.assume(format!(
                "The tool does not know the name of the operation in {place}. It takes the name as one that is different from each name that the tool knows."
            ));
        }

        start(self, SOME_OPERATION)
    }

    pub(crate) fn leaves_out_the_name(&mut self, name: &str, operation: &str, at: &At) {
        if name == SOME_OPERATION {
            self.unnamed.insert(format!("the name of the {operation} in {}", super::place(at)));
        }
    }
}
