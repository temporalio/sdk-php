use super::accepts::{given_name, hint_name};
use super::suspend::holds_object;
use super::{Compiler, NULL, unsupported};
use crate::ast::{At, Expr, Function, Hint, Kind as StatementKind, Node, Shape};
use crate::error::{Action, Error, Result};
use crate::routine::Place;
use crate::routine::{Control, Frame};
use crate::tla;
use crate::types::{Kind, WORKFLOW};
use std::rc::Rc;

pub const RESULT_ORIGIN: &str = "result";
const RETURN_TYPE: Action = Action::Change("a declared return type");

impl<'a> Compiler<'a> {
    pub(super) fn leave(&mut self, value: Option<&Expr>, reachable: bool, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let mut kind = value.map_or_else(|| Ok(Kind::Null.into()), |value| self.expression_type(value, &frame.environment))?;
        if let Some(value) = value.filter(|_| self.main.as_ref().is_some_and(|main| Rc::ptr_eq(main, &frame.environment.function))) {
            let origin = self.origin(value, &kind);
            self.record_origin(RESULT_ORIGIN.into(), origin);
        }
        let continuations = self.continuations;
        let function = frame.environment.function.clone();
        let is_coroutine = frame.returns.is_none();
        let delegated = value.filter(|_| is_coroutine && kind.kind == Kind::Generator && !function.is_generator());
        if let Some(value) = delegated.filter(|value| is_in_try(value, &function)) {
            return unsupported(&value.at, "return of a generator in a try statement");
        }
        let catch = self.catch.clone();
        let mut result = match (delegated, value) {
            (Some(value), _) => self.delegate(value, true, frame)?,
            (None, Some(value)) => self.expression(value, frame)?,
            (None, None) => NULL.into(),
        };
        self.catch = catch;
        let continues = self.continuations > continuations;
        let declared = function.result.as_ref().filter(|hint| !function.is_generator() && !matches!(hint, Hint::Name(name) if name == "void"));
        let fits = match declared {
            Some(hint) if value.is_some() && kind.kind != Kind::Never => {
                self.fits(hint, &kind, &frame.environment.scope)?
                    || self.accepts(hint, &kind, &frame.environment.scope)?.is_none()
                        && self.assumes_fit(&kind, hint, &format!("the result of {}::{}()", frame.environment.scope, function.name), at)?
            }
            _ => true,
        };
        if let Some(hint) = declared.filter(|_| !fits || value.is_none() && reachable) {
            let problem = match value {
                None if matches!(hint, Hint::Name(name) if name == "never") => Some("never-returning method must not implicitly return".to_string()),
                None => hint_name(hint).map(|name| format!("Return value must be of type {name}, none returned")),
                Some(_) if self.accepts(hint, &kind, &frame.environment.scope)? == Some(true) => {
                    hint_name(hint).map(|name| format!("Return value must be of type {name}, null returned"))
                }
                Some(_) if kind.kind == Kind::Null || self.accepts(hint, &kind, &frame.environment.scope)? == Some(false) && self.is_strict(at)? => {
                    given_name(&kind).zip(hint_name(hint)).map(|(given, name)| format!("Return value must be of type {name}, {given} returned"))
                }
                Some(_) => return unsupported(at, "return of a value that can fail the return type"),
            };
            let Some(problem) = problem.filter(|_| function.shape == Shape::Method) else {
                return unsupported(at, "return of a value that can fail the return type");
            };
            let message = format!("{}::{}(): {problem}", frame.environment.scope, function.name);
            if value.is_none() || self.accepts(hint, &kind, &frame.environment.scope)? != Some(true) {
                return self.type_error(&message, frame, at);
            }
            let place = self.slot(frame, "result");
            self.store(&place, &result, at)?;
            let (failed, returned) = (self.next(frame, at), self.next(frame, at));
            self.branch(&format!("{} = Null", self.load(&place)), &failed, &returned, &failed, at)?;
            self.type_error(&message, frame, at)?;
            self.jump(&returned, &returned, at)?;
            result = self.load(&place);
        }
        if delegated.is_some() {
            kind = kind.element_or_mixed();
        }
        let follows = is_coroutine && kind.is(&[Kind::Promise, Kind::Scope]);
        let gives_object = kind.element.as_ref().is_some_and(|element| element.kind == Kind::Object || holds_object(element));
        if let Some(value) = value.filter(|_| follows && gives_object)
            && !self.starts_operation(value, frame)?
        {
            return unsupported(at, "return of a promise that gives an object");
        }
        match kind.kind {
            Kind::Never => return Ok(()),
            Kind::Ambiguous => return Err(Error::refused(at, "The type of the returned value is not known", &RETURN_TYPE)),
            Kind::Generator if is_coroutine => return unsupported(at, "generator as the result of a coroutine"),
            _ if is_coroutine && self.library_call.is_none() && self.types.is_unknown(&kind)? => {
                let owner = if frame.environment.function.shape == Shape::Method { "method" } else { "closure" };
                return Err(Error::refused(at, format!("Unsupported value that the model does not know as the result of a {owner}"), &RETURN_TYPE));
            }
            _ if follows && kind.nullable => return unsupported(at, "nullable promise"),
            _ if follows => result = self.promise(result, &kind),
            _ => {}
        }
        if frame.exports {
            result = if follows { self.export(result, &kind, at)? } else { self.encoded(result, &kind, at)? };
        }

        if let Some((block, slot)) = &frame.returns {
            self.store(slot, &result, at)?;
            return self.unwind(frame, 0, &mut |compiler| {
                let next = compiler.next(frame, at);
                compiler.jump(block, &next, at)
            });
        }
        if reachable && !continues && self.main.as_ref().is_some_and(|main| Rc::ptr_eq(main, &frame.environment.function)) {
            self.locate("CompleteWorkflow", "", at);
        }
        if !frame.has_finally() {
            return self.finish_return(result, follows, frame, at);
        }
        let slot = self.slot(frame, "result");
        if !follows {
            self.store(&slot, &result, at)?;
            return self.unwind(frame, 0, &mut |compiler| compiler.finish_return(compiler.load(&slot), follows, frame, at));
        }
        self.store_promise(&slot, &result, at)?;
        self.unwind(frame, 0, &mut |compiler| compiler.finish_return(compiler.load_promise(&slot), follows, frame, at))
    }

    pub(super) fn store_promise(&mut self, place: &Place, value: &str, at: &At) -> Result<()> {
        let stored = if self.merged { tla::record(&[("promise", value.to_string())]) } else { value.to_string() };

        self.store(place, &stored, at)
    }

    pub(super) fn load_promise(&self, place: &Place) -> String {
        let value = self.load(place);

        if self.merged { format!("{value}.promise") } else { value }
    }

    fn starts_operation(&self, expression: &Expr, frame: &Frame) -> Result<bool> {
        Ok(match &expression.node {
            Node::Method { owner, .. } => self.types.of(owner, &frame.environment)?.is(&[Kind::Activity, Kind::Child, Kind::Nexus]),
            Node::StaticMethod { class, name, .. } => class == WORKFLOW && name.starts_with("execute"),
            _ => false,
        })
    }

    pub(super) fn finish_return(&mut self, value: String, follows: bool, frame: &Frame, at: &At) -> Result<()> {
        let next = self.next(frame, at);

        self.finish("return", vec![("value", value), ("follow", tla::boolean(follows).into())], &[], &next, at)
    }

    fn unwind(&mut self, frame: &Rc<Frame>, depth: usize, exit: &mut dyn FnMut(&mut Self) -> Result<()>) -> Result<()> {
        let controls = frame.controls.borrow().clone();
        let catch = self.catch.clone();
        while frame.controls.borrow().len() > depth {
            let control = frame.controls.borrow_mut().pop();
            if let Some(Control::Finally { body, catch }) = control {
                self.catch = catch;
                self.statements(&body, frame)?;
            }
        }
        exit(self)?;
        *frame.controls.borrow_mut() = controls;
        self.catch = catch;

        Ok(())
    }

    pub(super) fn leave_loop(&mut self, levels: usize, is_break: bool, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let controls = frame.controls.borrow().clone();
        let loops = controls.iter().enumerate().rev().filter_map(|(depth, control)| match control {
            Control::Loop { exit, next } => Some((depth, if is_break { exit } else { next })),
            Control::Finally { .. } => None,
        });
        let Some(index) = levels.checked_sub(1) else {
            return Err(Error::at(at, "The level 0 of break or continue is not valid in PHP"));
        };
        let Some((depth, target)) = loops.into_iter().nth(index) else {
            return Err(Error::at(at, "The statement is not in a loop"));
        };

        self.unwind(frame, depth + 1, &mut |compiler| {
            let next = compiler.next(frame, at);
            compiler.jump(target, &next, at)
        })
    }

    pub(super) fn leave_guard(&mut self, end: &str, next: &str, has_finally: bool, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let depth = frame.controls.borrow().len() - usize::from(has_finally);

        self.unwind(frame, depth, &mut |compiler| compiler.jump(end, next, at))
    }
}

fn is_in_try(value: &Expr, function: &Function) -> bool {
    let mut found = false;
    for statement in &function.body {
        statement.walk(&mut |part| {
            found |= matches!(part.kind, StatementKind::Try { .. }) && part.any(&mut |node| std::ptr::eq(node, &value.node));
        });
    }

    found
}
