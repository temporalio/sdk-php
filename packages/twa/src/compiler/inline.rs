use super::{CONSTRUCTOR, Compiler, NO_CATCH, NULL, REFERENCE_ARGUMENT, WORKFLOW_OBJECT, unsupported};
use crate::ast::{Argument, At, Function};
use crate::compiler::statements::demand_body;
use crate::error::{Action, Error, INSTALL, Result};
use crate::php::is_php_data;
use crate::routine::{Frame, Link, Place};
use crate::types::Environment;
use std::collections::HashMap;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn inline(
        &mut self,
        environment: Rc<Environment>,
        values: &[(String, String)],
        object: Option<&Place>,
        caller: &Rc<Frame>,
        at: &At,
        link: Link,
    ) -> Result<String> {
        let function = environment.function.clone();
        demand_body(&environment.class, &function, at)?;
        if caller.runs(&function) {
            return unsupported(at, "recursion");
        }

        let start = (self.loops > 0).then(|| self.next(caller, at));
        let mut slots = HashMap::new();
        for (name, value) in values {
            if function.parameters.iter().any(|parameter| parameter.by_reference && &parameter.name == name) {
                let Some(place) = self.place(value, caller) else { return unsupported(at, REFERENCE_ARGUMENT) };
                slots.insert(name.clone(), place);
                continue;
            }
            if !self.types.variable(name, &environment)?.is_static() {
                let place = self.slot(caller, name);
                self.store(&place, value, at)?;
                slots.insert(name.clone(), Place { is_cell: function.refers(name), ..place });
            }
        }
        if let Some(object) = object {
            slots.insert("this".into(), object.clone());
        }
        let given: Vec<String> = slots.keys().cloned().collect();
        let entry = self.block.clone();
        if let Some(start) = &start {
            self.jump(start, start, at)?;
        }
        let end = self.next(caller, at);
        let result = self.slot(caller, "t");
        let mut frame = Frame::new(environment, caller.routine, link, Some(caller.clone()));
        frame.slots = slots.into();
        frame.returns = Some((end.clone(), result.clone()));
        let frame = Rc::new(frame);
        self.share_variables(&frame, at)?;

        if function.name == CONSTRUCTOR {
            self.promote(&function, &frame)?;
        }
        let catch = self.catch.clone();
        let body = self.in_options(false, |compiler| compiler.body(&frame, at));
        self.catch = catch;
        body?;
        if start.is_some() {
            self.block = entry;
            self.clear_variables(&frame, &given, at)?;
        }
        self.block = Some(end);

        Ok(self.load(&result))
    }

    pub(crate) fn inline_method(
        &mut self,
        class: &str,
        method: &Rc<Function>,
        owner: String,
        arguments: &[Argument],
        frame: &Rc<Frame>,
        at: &At,
    ) -> Result<String> {
        let environment = self.types.call(class, method, arguments, &frame.environment)?;

        self.inline_function(environment, owner, arguments, false, frame, at)
    }

    pub(super) fn user_method(&mut self, class: &str, name: &str, owner: String, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        self.method_call(class, &self.project.called_method(at, &frame.environment.scope, class, name)?, owner, arguments, frame, at)
    }

    pub(super) fn method_call(
        &mut self,
        class: &str,
        method: &Rc<Function>,
        owner: String,
        arguments: &[Argument],
        frame: &Rc<Frame>,
        at: &At,
    ) -> Result<String> {
        demand_body(class, method, at)?;
        if method.is_generator() {
            let binds_this = owner != WORKFLOW_OBJECT;
            let is_split = binds_this && self.splits(arguments, frame);
            let owner = self.hold(owner, is_split, frame, at)?;
            let Some(values) = self.arguments(&method.scope, method, arguments, frame, at)? else { return Ok(NULL.into()) };
            self.writable(at)?;
            if method.parameters.iter().any(|parameter| parameter.by_reference) {
                return unsupported(at, "parameter by reference of a generator that runs later");
            }
            let running = self.running_entry(class, method, frame);
            if running.is_none() && frame.runs(method) {
                return unsupported(at, "recursion");
            }
            let environment = self.types.call(class, method, arguments, &frame.environment)?;
            let routine = match running {
                Some(entry) => format!("New_{entry}"),
                None => self.routine(environment, None, false, binds_this, None)?,
            };
            let owner = self.held(&owner);
            let passed = ["0".to_string()].into_iter().chain(binds_this.then_some(owner)).chain(values.into_iter().map(|(_, value)| value));
            return Ok(format!("{routine}({})", passed.collect::<Vec<_>>().join(", ")));
        }
        if self.pure {
            return self.pure_method(class, method, &owner, arguments, frame, at);
        }

        match self.attempt(frame, &mut |compiler| compiler.pure_method(class, method, &owner, arguments, frame, at)) {
            Some(value) => Ok(value),
            None => self.inline_method(class, method, owner, arguments, frame, at),
        }
    }

    pub(super) fn foreign_call(&mut self, call: &str, class: &str, arguments: &[Argument], frame: &Rc<Frame>) -> Result<String> {
        let (source, action) = match is_php_data(class) {
            true => ("is a class of PHP that the model does not contain", Action::None),
            false => ("has no source in the project", INSTALL),
        };
        for argument in arguments {
            let passed = self.types.of(&argument.value, &frame.environment)?;
            if !self.types.is_foreign_data(&passed)? {
                let reason = format!("Unsupported argument of {call}() that is not data: the class {class} {source}");
                return Err(Error::refused(&argument.value.at, reason, &action));
            }
        }

        self.passed_to_unknown_code(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)
    }

    pub(super) fn without_null(&mut self, value: &str, message: &str, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if self.pure || !self.is_strict(at)? {
            return unsupported(at, "argument of from() or tryFrom() that can be null");
        }
        let place = self.slot(frame, "value");
        self.store(&place, value, at)?;
        let (failed, passed) = (self.next(frame, at), self.next(frame, at));
        self.branch(&format!("{} = Null", self.load(&place)), &failed, &passed, &failed, at)?;
        self.type_error(message, frame, at)?;
        self.jump(&passed, &passed, at)?;

        Ok(self.load(&place))
    }

    fn promote(&mut self, constructor: &Function, frame: &Rc<Frame>) -> Result<()> {
        for parameter in constructor.parameters.iter().filter(|parameter| parameter.promoted) {
            let kind = self.types.variable(&parameter.name, &frame.environment)?;
            if let Some(property) = self.project.property(&frame.environment.scope, &parameter.name)? {
                self.types.learn_property(&frame.environment.class, &property, kind.clone())?;
            }
            if !kind.is_static() {
                let (id, value) = (self.read("this", frame, &parameter.at)?, self.read(&parameter.name, frame, &parameter.at)?);
                self.store_property(&id, &parameter.name, &value, &parameter.at)?;
            }
        }

        Ok(())
    }

    pub(super) fn inline_function(
        &mut self,
        environment: Rc<Environment>,
        owner: String,
        arguments: &[Argument],
        leaves: bool,
        frame: &Rc<Frame>,
        at: &At,
    ) -> Result<String> {
        let object = if owner == WORKFLOW_OBJECT {
            None
        } else {
            let object = self.slot(frame, "this");
            self.store(&object, &owner, at)?;
            Some(object)
        };
        let function = environment.function.clone();
        let Some(values) = self.arguments(&environment.scope, &function, arguments, frame, at)? else { return Ok(NULL.into()) };
        if leaves {
            self.catch = NO_CATCH.into();
        }

        self.inline(environment, &values, object.as_ref(), frame, at, Link::Call)
    }
}
