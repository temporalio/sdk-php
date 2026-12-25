use super::library::Named;
use super::operands::opened;
use super::target::{Target, no_object};
use super::{Bind, Request, Steps};
use crate::index::class::{Class, Method};
use crate::index::scope::Scope;
use crate::late::{Called, Callee};
use twa_ir::graph::{Argument, Creation, Instruction, Nothing, Operand, Reach};

impl Bind<'_> {
    pub(super) fn call(&self, called: &Called, steps: &mut Steps<'_>) -> Operand {
        let target = self.target(&called.callee, steps);
        if matches!(target, Target::Unknown(_))
            && let Some((target, forwarded)) = self.forwarded(called, steps)
        {
            let value = self.call_target(target, forwarded, steps);

            return self.claimed(value, &called.callee, steps);
        }

        self.call_target(target, called.clone(), steps)
    }

    fn call_target(&self, target: Target, called: Called, steps: &mut Steps<'_>) -> Operand {
        let functions = self.targets(&target, steps);
        let is_shared = |position: usize| functions.iter().any(|function| self.taken(*function, position, None).is_some_and(|taken| taken.is_shared));
        let is_known = !matches!(target, Target::Unknown(_) | Target::Library { .. } | Target::LibraryFunction(_));
        let arguments = if is_known { opened(&called.arguments, is_shared, steps) } else { called.arguments.clone() };
        let called = Called { arguments, ..called };
        let called = match self.typed_arguments(&target, &functions, &called, &self.here(steps), steps) {
            Ok(called) => called,
            Err(unknown) => return unknown,
        };
        match target {
            Target::Value(value) => {
                let value = if let Operand::Function(function) = value { Operand::Function(self.copied(function, &called.arguments, steps)) } else { value };

                steps.emit(Instruction::Call(value, called.arguments.clone()))
            }
            Target::Methods { owner, targets } => {
                let targets = targets.into_iter().map(|(class, function)| (class, self.copied(function, &called.arguments, steps))).collect();
                let method = steps.emit(Instruction::New(Creation::Method { owner, targets }));

                steps.emit(Instruction::Call(method, called.arguments.clone()))
            }
            Target::Native { function, receiver } => self.native(function, receiver, &called, steps),
            Target::Library { class, name, method, receiver } => self.library_call(&class, &name, method.as_deref(), receiver, &called, steps),
            Target::LibraryFunction(name) => self.library_function(&name, &called, steps),
            Target::Object { class, constructor } => self.new_object(&class, constructor, &called, steps),
            Target::ObjectOfAbsent { class, constructor } => {
                let object = steps.emit(Instruction::New(Creation::Object { class, fields: vec![] }));
                self.native(constructor, Some(object.clone()), &called, steps);

                object
            }
            Target::NoObject { receiver, name } => no_object(receiver, &name, steps),
            Target::Unknown(reason) => {
                let reach = self.lent(&called, steps);

                let value = steps.unknown("Call", reason, reach);

                self.claimed(value, &called.callee, steps)
            }
        }
    }

    pub(super) fn library_call(
        &self,
        class: &Class,
        name: &str,
        method: Option<&Method>,
        receiver: Option<Operand>,
        called: &Called,
        steps: &mut Steps<'_>,
    ) -> Operand {
        let arguments = match method {
            Some(method) => self.declared_operands(method.function, &method.scope, &called.arguments, steps).map(|arguments| (arguments, vec![])),
            None => with_names(&called.arguments),
        };
        match arguments {
            Some((arguments, named)) => self.library.call(&Request { bind: self, class: Some(class), name, method, receiver, arguments, named }, steps),
            None => steps.unknown("Call", format!("the arguments of {}::{name}", class.name()), values(called)),
        }
    }

    fn library_function(&self, name: &str, called: &Called, steps: &mut Steps<'_>) -> Operand {
        let scope = Scope { class: "".into(), parent: None };
        let arguments = match self.index.function(name) {
            Ok(function) => self.declared_operands(function, &scope, &called.arguments, steps),
            Err(_) => plain(&called.arguments),
        };
        match arguments {
            Some(arguments) => self.library.call(&Request { bind: self, class: None, name, method: None, receiver: None, arguments, named: vec![] }, steps),
            None => steps.unknown("Call", format!("the arguments of {name}"), values(called)),
        }
    }
}

pub(super) fn values(called: &Called) -> Reach<Nothing> {
    match called.callee {
        Callee::ParentHook { .. } => Reach::Frame,
        ref callee => Reach::Values(owner(callee).into_iter().chain(called.arguments.iter().map(Argument::operand)).cloned().collect()),
    }
}

pub(super) fn owner(callee: &Callee) -> Option<&Operand> {
    match callee {
        Callee::Method { receiver: value, .. } | Callee::Value(value) => Some(value),
        Callee::Above { object, .. } => object.as_ref(),
        Callee::Function(_) | Callee::ClassMethod { .. } | Callee::New(_) | Callee::ParentHook { .. } => None,
    }
}

pub(super) fn plain(arguments: &[Argument]) -> Option<Vec<Operand>> {
    arguments.iter().map(|argument| if let Argument::Value(value) = argument { Some(value.clone()) } else { None }).collect()
}

fn with_names(arguments: &[Argument]) -> Option<(Vec<Operand>, Named)> {
    let first = arguments.iter().position(|argument| matches!(argument, Argument::Named(..))).unwrap_or(arguments.len());
    let named = |argument: &Argument| if let Argument::Named(name, value) = argument { Some((name.clone(), value.clone())) } else { None };

    Some((plain(&arguments[..first])?, arguments[first..].iter().map(named).collect::<Option<_>>()?))
}
