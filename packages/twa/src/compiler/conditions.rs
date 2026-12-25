use super::items::unique;
use super::order::is_write;
use super::variables::into;
use super::{Compiler, unsupported};
use crate::ast::{Argument, Expr, Function, Hint, Node, Parameter};
use crate::error::Result;
use crate::routine::{Frame, Link};
use crate::tla;
use crate::types::{Environment, Kind, Type, is_mutex, is_relative};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(crate) fn closures(&mut self, arguments: &[Argument], frame: &Rc<Frame>) -> Result<String> {
        let mut last = 0;
        for (position, argument) in arguments.iter().enumerate() {
            if !matches!(argument.value.node, Node::Closure(_)) && self.breaks(&argument.value, frame) {
                last = position;
            }
        }
        let mut saved = vec![];
        let mut closures = vec![];
        for (position, argument) in arguments.iter().enumerate() {
            if position == 0
                && let Node::Closure(function) = &argument.value.node
            {
                self.check_condition_reads(function, frame, &argument.value.at)?;
                self.checked_conditions.push(Rc::as_ptr(function));
            }
            let closure = self.await_condition(&argument.value, frame)?;
            if position < last {
                let place = self.slot(frame, "condition");
                self.store(&place, &closure, &argument.value.at)?;
                saved.push((position, place));
            }
            closures.push(closure);
        }
        for (position, place) in saved {
            closures[position] = self.load(&place);
        }

        Ok(tla::sequence(closures))
    }

    pub(crate) fn await_condition(&mut self, value: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(value, &frame.environment)?;
        if kind.is(&[Kind::Promise, Kind::Scope]) && !kind.nullable {
            let promise = self.expression(value, frame)?;
            return Ok(format!("[promise |-> {}]", self.promise(promise, &kind)));
        }
        let Some(class) = kind.class.as_ref().filter(|_| is_mutex(&kind) && kind.kind == Kind::Object && !kind.nullable) else {
            return self.pure_closure(value, frame, false);
        };
        let mutex = self.expression(value, frame)?;
        let is_locked = self.project.method_at(&value.at, class, "isLocked")?;
        let name = unique(&format!("{}_condition", self.label(&frame.environment, &value.at)), |name| self.conditions.contains_key(name));
        let block = self.block.take();
        self.pure = true;
        let locked = self.pure_method(class, &is_locked, "closure.vars.mutex", &[], frame, &value.at);
        self.pure = false;
        self.block = block;
        self.conditions.insert(name.clone(), format!("~{}", locked?));

        Ok(tla::record(&[("pc", tla::string(&name)), ("up", "c".into()), ("vars", tla::fields(&[("mutex", mutex)]))]))
    }

    pub(crate) fn promise_callback(
        &mut self,
        callback: &Expr,
        function: &Rc<Function>,
        element: &Type,
        rejected: bool,
        frame: &Rc<Frame>,
    ) -> Result<(String, bool)> {
        self.writable(&callback.at)?;
        if let Some(parameter) = function.parameters.first().filter(|_| !rejected) {
            self.types.learn_parameter(function, parameter, element.clone())?;
        }
        let assumed = self.assumed();
        if matches!(callback.node, Node::Closure(_))
            && !self.types.returned(&frame.environment.child(function))?.is(&[Kind::Scope, Kind::Promise])
            && let Ok(test) = self.pure_closure(callback, frame, true)
        {
            return Ok((test, false));
        }
        self.forget_assumed(assumed);
        if let Some(parameter) = function.parameters.first().filter(|_| !rejected) {
            self.check_callback(parameter, element, frame)?;
        }
        let routine = match callback.node {
            Node::Closure(_) => self.closure(function, frame, &callback.at)?,
            _ => self.expression(callback, frame)?,
        };
        let captured = self.captured_names(function, frame)?;
        let into = function.parameters.first().map_or_else(String::new, |parameter| into(parameter, &captured));

        Ok((format!("([into |-> {}] @@ {routine})", tla::string(&into)), true))
    }

    pub(crate) fn check_effect_changes(&mut self, closure: &Rc<Environment>, frame: &Rc<Frame>) -> Result<()> {
        let shared: Vec<&str> = closure.function.uses.iter().filter(|item| item.by_reference).map(|item| item.name.as_str()).collect();
        let is_local = |target: &Expr| target_variable(target).is_some_and(|name| name != "this" && !shared.contains(&name));
        let called = Rc::new(Frame::new(closure.clone(), frame.routine, Link::Inline, Some(frame.clone())));
        let mut parts = vec![];
        for statement in &closure.function.body {
            statement.walk(&mut |statement| {
                for expression in statement.expressions() {
                    expression.walk(&mut |part| parts.push(part));
                }
            });
        }
        for part in parts {
            let is_change = match &part.node {
                Node::Assign(target, _) | Node::Compound(_, target, _) | Node::Increment { target, .. } => !is_local(target),
                Node::Function { arguments, .. } if is_write(&part.node) => !arguments.first().is_some_and(|argument| is_local(&argument.value)),
                Node::Method { owner, .. } => self.types.of(owner, &closure.clone())?.kind == Kind::Object && self.changes(part, &called),
                Node::StaticMethod { class, .. } => is_relative(class) && self.changes(part, &called),
                Node::Invoke { .. } | Node::Yield(_) | Node::YieldFrom(_) => self.changes(part, &called),
                _ => false,
            };
            if is_change {
                return unsupported(&part.at, "change in a side effect with a value that the model does not know");
            }
        }

        Ok(())
    }

    pub(crate) fn captured_names(&self, function: &Rc<Function>, frame: &Rc<Frame>) -> Result<Vec<String>> {
        match self.literals.iter().find(|literal| Rc::ptr_eq(&literal.function, function)) {
            Some(literal) => Ok(literal.captures.clone()),
            None => self.captures(function, Some(frame)),
        }
    }

    pub(crate) fn check_callback(&mut self, parameter: &Parameter, given: &Type, frame: &Rc<Frame>) -> Result<()> {
        let Some(hint) = &parameter.hint else { return Ok(()) };
        let fits = self.fits(hint, given, &frame.environment.scope)?
            || self.assumes_fit(given, hint, &format!("the argument ${} of a promise callback", parameter.name), &parameter.at)?;
        if given.kind == Kind::Object || !fits {
            return unsupported(&parameter.at, format_args!("argument that can fail the type of the parameter ${}", parameter.name));
        }

        Ok(())
    }
}

pub(super) fn target_variable(target: &Expr) -> Option<&str> {
    match &target.node {
        Node::Variable(name) => Some(name),
        Node::Property { owner, .. } => target_variable(owner),
        Node::Index { array, .. } => target_variable(array),
        _ => None,
    }
}

pub(crate) fn caught_class(parameter: &Parameter) -> Option<&str> {
    match &parameter.hint {
        Some(Hint::Name(name)) if name != "Throwable" && !parameter.by_reference && !parameter.variadic => Some(name),
        _ => None,
    }
}
