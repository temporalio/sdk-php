use super::hydrate::Field;
use super::{Compiler, NULL, WORKFLOW_OBJECT, unsupported};
use crate::ast::{Argument, At, Expr, Function, Node};
use crate::callable_value::facade_entry;
use crate::callable_value::facade_method;
use crate::error::{Error, Result};
use crate::function_reference::refuses_count;
use crate::routine::{Frame, Link};
use crate::tla;
use crate::types::{Environment, Kind, bind, check_type};
use std::rc::Rc;

pub(super) struct Literal {
    pub(super) function: Rc<Function>,
    pub(super) captures: Vec<String>,
    pub(super) entries: Vec<String>,
    pub(super) creators: Vec<Option<Rc<Frame>>>,
}

impl<'a> Compiler<'a> {
    pub(crate) fn call_closure(&mut self, environment: &Rc<Environment>, callee: &Expr, arguments: &[Argument], frame: &Rc<Frame>) -> Result<String> {
        let at = &callee.at;
        if !environment.parent.as_ref().is_some_and(|parent| Rc::ptr_eq(parent, &frame.environment)) {
            return unsupported(at, "call of a closure from another function");
        }
        let function = environment.function.clone();
        for (parameter, given) in function.parameters.iter().zip(bind(&function.parameters, arguments).unwrap_or_default()) {
            if let Some(value) = given.map(|index| &arguments[index].value) {
                check_type(&self.types.declared(parameter.hint.as_ref())?, &self.types.given(value, &frame.environment)?, &value.at)?;
            }
        }
        let is_new = matches!(callee.node, Node::Closure(_));
        let closure = if is_new { String::new() } else { self.expression(callee, frame)? };
        let is_split = self.splits(arguments, frame);
        let mut captured = vec![];
        for name in self.captures(&function, Some(frame))?.into_iter().filter(|name| name != "this") {
            let value = if is_new { self.captured(&name, &function, frame, at)? } else { format!("{closure}.vars.{}", tla::identifier(&name)) };
            captured.push((name, self.hold(value, is_split, frame, at)?));
        }
        let Some(mut values) = self.arguments(&environment.scope, &function, arguments, frame, at)? else { return Ok(NULL.into()) };
        values.extend(captured.iter().map(|(name, value)| (name.clone(), self.held(value))));
        let pure = self.attempt(frame, &mut |compiler| {
            let called = Frame::new(environment.clone(), frame.routine, Link::Inline, Some(frame.clone()));
            compiler.bind_values(&called, &values);
            compiler.pure_body(&function.body, &[], &Rc::new(called))
        });

        match pure {
            Some(value) => Ok(value),
            None => self.inline(environment.clone(), &values, None, frame, at, Link::Inline),
        }
    }

    pub(super) fn splits(&mut self, arguments: &[Argument], frame: &Rc<Frame>) -> bool {
        !self.pure && arguments.iter().any(|argument| self.changes(&argument.value, frame))
    }

    pub(super) fn hold(&mut self, value: String, is_split: bool, frame: &Rc<Frame>, at: &At) -> Result<Field> {
        if !is_split {
            return Ok(Field::Literal(value));
        }
        let place = self.slot(frame, "held");
        self.store(&place, &value, at)?;

        Ok(Field::Held(place))
    }

    pub(super) fn held(&self, field: &Field) -> String {
        match field {
            Field::Literal(value) => value.clone(),
            Field::Held(place) => self.load(place),
        }
    }

    pub(super) fn invoke(&mut self, callee: &Expr, arguments: &[Argument], is_yielded: bool, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let kind = self.types.of(callee, &frame.environment)?;
        if let (Kind::Object, Some(class)) = (kind.kind, &kind.class) {
            let owner = self.object(callee, frame)?;
            return self.user_method(class, "__invoke", owner, arguments, frame, at);
        }
        if kind.closures.is_empty() {
            return Err(Error::at(at, "The called closure is not known"));
        }
        if let Some(call) = kind.closure().and_then(|closure| self.types.call_of_reference(&closure.function, arguments, callee)) {
            return self.expression(&call, frame);
        }
        let is_local = kind.closure().is_some_and(|closure| closure.parent.as_ref().is_some_and(|parent| Rc::ptr_eq(parent, &frame.environment)));
        let is_generator = kind.closures[0].function.is_generator();
        if is_local && !is_generator {
            return self.call_closure(&kind.closures[0], callee, arguments, frame);
        }
        if is_generator && !arguments.is_empty() {
            return unsupported(at, "arguments of a generator closure");
        }
        if is_generator && !is_local && !is_yielded {
            return unsupported(at, "call of a generator closure from another function that does not yield the call");
        }
        if is_generator {
            return self.expression(callee, frame);
        }
        let closure = self.expression(callee, frame)?;
        let is_split = !self.pure && kind.closures.len() > 1 || self.splits(arguments, frame);
        let closure = self.hold(closure, is_split, frame, at)?;
        self.dispatch(&kind.closures, &closure, arguments, frame, at)
    }

    pub(super) fn dispatch(&mut self, closures: &[Rc<Environment>], closure: &Field, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let Some((first, rest)) = closures.split_first() else {
            return Ok(NULL.into());
        };
        if rest.is_empty() {
            return self.call_literal(first, closure, arguments, frame, at);
        }
        let entries: Vec<String> = match (facade_method(&first.function), self.literals.iter().find(|literal| Rc::ptr_eq(&literal.function, &first.function))) {
            (Some(name), _) => vec![facade_entry(&name)],
            (None, Some(literal)) => literal.entries.iter().map(|entry| tla::string(entry)).collect(),
            (None, None) => return unsupported(&first.function.at, "call of a closure before the code that creates it"),
        };
        let test = format!("{}.pc \\in {{{}}}", self.held(closure), entries.join(", "));

        self.choose(
            &test,
            &mut |compiler| compiler.call_literal(first, closure, arguments, frame, at),
            &mut |compiler| compiler.dispatch(rest, closure, arguments, frame, at),
            frame,
            at,
        )
    }

    fn call_literal(&mut self, environment: &Rc<Environment>, closure: &Field, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let function = environment.function.clone();
        if let Some(call) = self.types.call_of_reference(&function, arguments, &Expr { at: at.clone(), node: Node::Null }) {
            return self.expression(&call, frame);
        }
        if refuses_count(&function, arguments.len()) {
            return unsupported(at, format_args!("number of arguments of the reference to {}()", function.name));
        }
        let Some(literal) = self.literals.iter().find(|literal| Rc::ptr_eq(&literal.function, &function)) else {
            return unsupported(&function.at, "call of a closure before the code that creates it");
        };
        let captures = literal.captures.clone();
        for (parameter, given) in function.parameters.iter().zip(bind(&function.parameters, arguments).unwrap_or_default()) {
            if let Some(value) = given.map(|index| &arguments[index].value) {
                check_type(&self.types.declared(parameter.hint.as_ref())?, &self.types.given(value, &frame.environment)?, &value.at)?;
            }
        }
        let Some(mut values) = self.arguments(&environment.scope, &function, arguments, frame, at)? else { return Ok(NULL.into()) };
        let closure = self.held(closure);
        for name in &captures {
            values.push((name.clone(), format!("{closure}.vars.{}", tla::identifier(name))));
        }
        if !captures.iter().any(|name| name == "this") {
            values.push(("this".into(), WORKFLOW_OBJECT.into()));
        }
        let pure = self.attempt(frame, &mut |compiler| {
            let called = Frame::new(environment.clone(), frame.routine, Link::Inline, Some(frame.clone()));
            compiler.bind_values(&called, &values);
            compiler.pure_body(&function.body, &[], &Rc::new(called))
        });

        match pure {
            Some(value) => Ok(value),
            None => self.inline(environment.clone(), &values, None, frame, at, Link::Inline),
        }
    }

    pub(super) fn called(&mut self, environment: Rc<Environment>, argument: &str, frame: &Rc<Frame>, at: &At) -> Result<Rc<Frame>> {
        let callback = environment.function.clone();
        let called = Frame::new(environment, frame.routine, Link::Inline, Some(frame.clone()));
        for name in self.captures(&callback, Some(frame))?.into_iter().filter(|name| name != "this") {
            let value = self.read(&name, frame, at)?;
            called.bindings.borrow_mut().insert(name, value);
        }
        called.bindings.borrow_mut().extend(callback.parameters.iter().map(|parameter| (parameter.name.clone(), argument.to_string())));

        Ok(Rc::new(called))
    }
}
