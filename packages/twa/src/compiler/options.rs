use super::{Compiler, NULL, place, unsupported};
use crate::ast::{Argument, At, Expr, Node};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::is_options_class;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(crate) fn in_options<T>(&mut self, sets_option: bool, compile: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let outer = std::mem::replace(&mut self.sets_option, sets_option);
        let result = compile(self);
        self.sets_option = outer;

        result
    }

    pub(super) fn option_setter(&mut self, class: &str, name: &str, owner: &Expr, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let is_split = self.splits(arguments, frame);
        let owner = self.expression(owner, frame)?;
        let owner = self.hold(owner, is_split, frame, at)?;
        if self.types.guesses_in_a_method(arguments, &frame.environment)? {
            let place = place(self.shown(at));
            self.assume_no_error(
                format!("The code of the argument of {name}() in {place} takes a branch on data that the tool does not know. The model does not run this code and assumes that it ends and raises no PHP error."),
                format!("the code of the argument of {name}() in {place} raises no PHP error"),
            );
        } else if let Some(method) = self.project.method(class, name)? {
            self.arguments(class, &method, arguments, frame, at)?;
        } else {
            self.values(arguments, frame)?;
        }

        Ok(self.held(&owner))
    }

    pub(super) fn made_options(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<Option<String>> {
        let class = match &expression.node {
            Node::New { class, .. } => class,
            Node::StaticMethod { class, name, .. } if name == "new" => class,
            Node::Method { owner, .. } => match options_class(owner) {
                Some(class) if self.project.find(class)?.is_none() => class,
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        if !is_options_class(class) || !self.sets_option && self.project.find(class)?.is_some() {
            return Ok(None);
        }
        self.in_options(true, |compiler| compiler.operands(&expression.children(), frame))?;

        Ok(Some(NULL.into()))
    }

    pub(crate) fn then_evaluate_options(&mut self, payload: String, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let is_payload = |(position, argument): &(usize, &Argument)| match argument.name.as_deref() {
            Some(name) => ["name", "type", "operation", "args"].contains(&name),
            None => *position < 2,
        };
        let (payloads, options): (Vec<_>, Vec<_>) = arguments.iter().enumerate().partition(is_payload);
        let is_first = matches!((payloads.last(), options.first()), (Some((payload, _)), Some((option, _))) if option < payload);
        let options: Vec<_> = options.into_iter().map(|(_, argument)| &argument.value).collect();
        if is_first && options.iter().any(|option| self.changes(option, frame)) {
            return unsupported(at, "effect in the options before the arguments of the operation");
        }

        self.then_evaluate([payload], &options, frame, at).map(|[payload]| payload)
    }

    pub(crate) fn then_evaluate<const N: usize>(&mut self, values: [String; N], rest: &[&Expr], frame: &Rc<Frame>, at: &At) -> Result<[String; N]> {
        let is_split = !self.pure && rest.iter().any(|expression| self.changes(expression, frame));
        let fields = values.into_iter().map(|value| self.hold(value, is_split, frame, at)).collect::<Result<Vec<_>>>()?;
        self.in_options(true, |compiler| compiler.operands(rest, frame))?;

        Ok(std::array::from_fn(|index| self.held(&fields[index])))
    }
}

fn options_class(expression: &Expr) -> Option<&str> {
    match &expression.node {
        Node::Method { owner, .. } => options_class(owner),
        Node::New { class, .. } | Node::StaticMethod { class, .. } => Some(class).filter(|class| is_options_class(class)).map(String::as_str),
        _ => None,
    }
}
