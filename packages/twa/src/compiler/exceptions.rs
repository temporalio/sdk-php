use super::routine::Initialization;
use super::{Compiler, NO_CATCH, NULL, PHP_ERROR};
use crate::ast::{At, Catch, Hint, Parameter, Statement};
use crate::error::{Error, Result};
use crate::model::CANCELED_FAILURE;
use crate::project::short_name;
use crate::routine::{Control, Frame};
use crate::{misuse, tla};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn dispatch_error(&mut self, root: String, initialization: &Initialization, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let swallows = initialization.swallows;
        self.block = Some(root);
        self.catch = NO_CATCH.into();
        let mut sets = if initialization.wraps { vec![self.subclasses("TypeError")] } else { vec![] };
        if swallows {
            sets.push(self.subclasses(misuse::INVALID_ARGUMENT));
        }
        let (caught, other) = (self.next(frame, at), self.next(frame, at));
        self.branch(&format!("{}.class \\in ({})", self.error(), sets.join(" \\cup ")), &caught, &other, &caught, at)?;
        let error = self.error();
        self.step(&format!("[{} EXCEPT !.phpError = IF @ = Null /\\ {error}.class \\in PhpErrors THEN {error} ELSE @]", self.state()), at)?;
        if swallows {
            self.finish_return(NULL.into(), false, frame, at)?;
        } else {
            let wrapped = format!("Throwable({}, {error}.message, {error})", tla::string(short_name(misuse::INVALID_ARGUMENT)));
            self.throw(wrapped, frame, at)?;
        }
        self.block = Some(other);

        self.throw(self.error(), frame, at)
    }

    pub(super) fn guard(&mut self, body: &[Statement], catches: &[Catch], finally: Option<&Rc<Vec<Statement>>>, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let outer = self.catch.clone();
        let (end, dispatch) = (self.next(frame, at), self.next(frame, at));
        let rethrow = finally.map(|_| self.next(frame, at));
        if !catches.is_empty() {
            self.assumed_calls.add_catch();
        }
        self.handles_cancellation |= finally.is_some();
        for class in catches.iter().flat_map(|catch| &catch.classes) {
            self.handles_cancellation |= self.project.is_a(CANCELED_FAILURE, class)? || self.project.is_a(class, CANCELED_FAILURE)?;
        }
        if let Some(finally) = finally {
            frame.controls.borrow_mut().push(Control::Finally { body: finally.clone(), catch: outer.clone() });
        }

        self.catch = dispatch.clone();
        self.statements(body, frame)?;
        self.catch = rethrow.clone().unwrap_or_else(|| outer.clone());
        self.leave_guard(&end, &dispatch, finally.is_some(), frame, at)?;

        for catch in catches {
            let (inner, next) = (self.next(frame, &catch.at), self.next(frame, &catch.at));
            let sets: Vec<_> = catch.classes.iter().map(|class| self.subclasses(class)).collect();
            let condition = format!("{}.class \\in {}", self.error(), if sets.len() == 1 { sets[0].clone() } else { format!("({})", sets.join(" \\cup ")) });
            self.branch(&condition, &inner, &next, &inner, &catch.at)?;
            if let Some(name) = &catch.variable {
                self.write(name, self.error(), frame, &catch.at)?;
            }
            self.cleanup(&catch.body, frame)?;
            self.leave_guard(&end, &next, finally.is_some(), frame, at)?;
        }

        if let (Some(rethrow), Some(finally)) = (rethrow, finally) {
            self.jump(&rethrow, &rethrow, at)?;
            frame.controls.borrow_mut().pop();
            let saved = self.slot(frame, "error");
            self.store(&saved, &self.error(), at)?;
            let replaced = self.next(frame, at);
            self.catch = replaced.clone();
            self.cleanup(finally, frame)?;
            self.catch = outer;
            self.throw(self.load(&saved), frame, at)?;
            self.block = Some(replaced);
            self.throw(format!("Chained({}, {})", self.error(), self.load(&saved)), frame, at)?;
        } else {
            self.throw(self.error(), frame, at)?;
        }
        self.block = Some(end);

        Ok(())
    }

    fn cleanup(&mut self, body: &[Statement], frame: &Rc<Frame>) -> Result<()> {
        let outer = std::mem::replace(&mut self.in_cleanup, true);
        let compiled = self.statements(body, frame);
        self.in_cleanup = outer;

        compiled
    }

    pub(super) fn error(&self) -> String {
        format!("{}.scopes[c].error", self.state())
    }

    pub(crate) fn subclasses(&mut self, class: &str) -> String {
        let name = format!("Subclasses_{}", tla::identifier(class));
        self.caught.insert(name.clone(), class.into());

        name
    }

    pub(crate) fn raise(&mut self, class: &str, message: String, frame: &Frame, at: &At) -> Result<String> {
        self.locate(PHP_ERROR, short_name(class), at);
        let error = format!("Throwable({}, {message}, Null)", self.throwable(class)?);
        self.throw(error, frame, at)?;

        Ok(NULL.into())
    }

    pub(crate) fn throwable(&mut self, class: &str) -> Result<String> {
        let name = short_name(class);
        let known = self.throwables.entry(name.into()).or_insert_with(|| class.into());
        if known != class {
            return Err(Error::Project(format!("The classes {class} and {known} have the same short name.")));
        }

        Ok(tla::string(name))
    }

    pub(super) fn type_error(&mut self, message: &str, frame: &Rc<Frame>, at: &At) -> Result<()> {
        self.raise("TypeError", tla::string(message), frame, at)?;

        Ok(())
    }
}

pub(crate) fn takes_each_error(parameter: &Parameter) -> bool {
    parameter.hint.as_ref().is_none_or(|hint| matches!(hint, Hint::Name(name) if name == "Throwable"))
}
