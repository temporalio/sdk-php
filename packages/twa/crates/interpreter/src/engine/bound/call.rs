use super::Result;
use crate::engine::execute::Flow;
use crate::engine::frame::{Activation, Bound, Frame, Held};
use crate::engine::object::Target;
use crate::engine::{Engine, Outcome};
use crate::value::{Name, Slot, Value, cell};
use std::cell::{Cell as Flag, RefCell};
use std::rc::Rc;
use twa_ir::graph::{Argument, FunctionId, Operand, Passing};
use twa_php::bind::Made;
use twa_php::declaration::Type;

impl Engine<'_> {
    pub fn keep_callables<'o>(&mut self, frame: &mut Frame, operands: impl Iterator<Item = &'o Operand>) -> Outcome<()> {
        for operand in operands {
            if let Operand::Register(register) = operand
                && let Held::Call(bound) = &frame.registers[*register]
            {
                frame.registers[*register] = Held::Value(self.closure_from((**bound).clone())?);
            }
        }

        Ok(())
    }

    pub fn call_known(&mut self, frame: &mut Frame, target: &Operand, passed: &[Argument]) -> Outcome<Held> {
        let entering = std::mem::take(&mut self.bound.entering);
        let bound = match target {
            Operand::Function(function) => match self.callee_of(frame, *function)? {
                Some(bound) => bound,
                None => {
                    let arguments = self.made_arguments(frame, passed)?;
                    self.bound.entering = entering;

                    return self.run_made(*function, arguments);
                }
            },
            Operand::Register(register) if matches!(frame.registers[*register], Held::Call(_)) => match std::mem::take(&mut frame.registers[*register]) {
                Held::Call(bound) => *bound,
                _ => return Err(self.unknown("Call", "no call")),
            },
            value => {
                let value = self.operand(frame, value)?;

                self.called(&value)?
            }
        };

        self.bound.entering = entering;
        let is_spread = passed.iter().any(|argument| matches!(argument, Argument::Spread(_)));
        if let (Target::User(_), false) = (&bound.target, is_spread) {
            self.expect_target(frame);
        }
        let before = if is_spread { None } else { self.before_call(frame) };
        let result = self.call_bound(frame, bound, passed);
        self.bound.watch.leave_target();
        if let Some(before) = before {
            self.after_call(frame, &before);
        }

        result
    }

    pub fn function_value(&mut self, function: FunctionId) -> Outcome<Value> {
        match self.bound_function(function)? {
            Some(bound) => self.closure_from(bound),
            None => Err(self.unknown("Operand", "a made function as a value")),
        }
    }

    pub fn bound_function(&mut self, function: FunctionId) -> Outcome<Option<Bound>> {
        match self.bound.graph.as_ref().and_then(|graph| graph.made.get(&function).cloned()) {
            Some(Made::Native(native)) => Ok(Some(Bound::plain(Target::Library(native.name().into())))),
            _ => self.plain_callee(function),
        }
    }

    fn callee_of(&mut self, frame: &Frame, function: FunctionId) -> Outcome<Option<Bound>> {
        let bound = self.plain_callee(function)?;
        if bound.is_none() && self.own_function(function).is_some() {
            self.find("Call", Result::Hole, frame.activation.line.get(), "a function that is not declared");

            return Err(self.unknown("Call", "a function that is not declared"));
        }

        Ok(bound)
    }

    fn plain_callee(&mut self, function: FunctionId) -> Outcome<Option<Bound>> {
        let Some(own) = self.own_function(function) else { return Ok(None) };
        let called = self.bound.graph.as_ref().and_then(|graph| graph.called(function));
        let Some((scope, called)) = called else {
            return Ok(self.functions.values().find(|known| known.id == own).map(|function| Bound::plain(Target::User(function.clone()))));
        };
        self.required_class(&scope)?;
        let late = self.required_class(&called)?;
        let method = self.method_with(&late, own, Some(&scope));

        Ok(method.map(|method| Bound {
            scope: method.scope.and_then(|scope| self.classes_by_id.get(&scope)).cloned(),
            late: Some(late),
            ..Bound::plain(Target::User(method))
        }))
    }

    fn made_arguments(&mut self, frame: &mut Frame, passed: &[Argument]) -> Outcome<Vec<Held>> {
        let mut arguments = vec![];
        for argument in passed {
            match argument {
                Argument::Value(value) => arguments.push(self.held(frame, value)?),
                Argument::Named(..) | Argument::Spread(_) => return Err(self.unknown("Call", "a name for an argument of a made routine")),
            }
        }

        Ok(arguments)
    }

    fn run_made(&mut self, function: FunctionId, arguments: Vec<Held>) -> Outcome<Held> {
        let made = self.bound.graph.as_ref().and_then(|graph| graph.made.get(&function).cloned());
        if let Some(Made::Case { class, name }) = &made {
            let class = self.required_class(class)?;

            return self.class_constant(&class, name, &class.name).map(Held::Value);
        }
        if let (Some(Made::Cases { class, kind }), [value]) = (&made, &arguments[..]) {
            let class = self.required_class(class)?;
            let is_same = matches!((&class.linked.declaration.backing, value.value()), (Some(Type::Int), Value::Int(_)) | (Some(Type::Text), Value::Text(_)));
            if !is_same {
                let bound = self.static_method(&class, kind.name(), false)?;

                return self.invoke(bound, vec![value.value()].into());
            }
        }
        let Some(bond) = self.made_bond(function) else {
            self.find("Call", Result::Hole, self.place().1, "a made routine without a context");

            return Err(self.unknown("Call", "a made routine without a context"));
        };
        let name = if matches!(made, Some(Made::Loop(_))) { Some(bond.ready.routine.name.clone()) } else { None };
        let activation = self.made_activation(name, &arguments);
        let ready = bond.ready.clone();
        self.stack.push(activation.clone());
        let result = self.frame_of(function, ready.routine.clone(), ready.dead.clone(), Some(bond), activation).and_then(|mut frame| {
            for (parameter, argument) in ready.routine.parameters.iter().zip(arguments) {
                let shared = match argument {
                    Held::Cell(shared) if parameter.passing == Passing::Cell => shared,
                    held => cell(held.into_value()),
                };
                frame.bind(parameter.slot, Some(shared));
            }

            self.execute(&mut frame)
        });
        self.stack.pop();
        match result? {
            Flow::Return(held) => Ok(held),
            Flow::Suspend { .. } => Err(self.unknown("Yield", "a wait in a made routine")),
        }
    }

    fn made_activation(&self, name: Option<Name>, arguments: &[Held]) -> Rc<Activation> {
        let caller = self.stack.last();
        let is_hidden = name.is_none();

        Rc::new(Activation {
            name,
            function: None,
            path: None,
            line: Flag::new(0),
            variables: Rc::default(),
            this: caller.and_then(|caller| caller.this.clone()),
            scope: caller.and_then(|caller| caller.scope.clone()),
            late: caller.and_then(|caller| caller.late.clone()),
            arguments: RefCell::new(arguments.iter().map(|held| Slot::Value(held.value())).collect()),
            named: vec![],
            closure: None,
            is_strict: false,
            is_hidden,
        })
    }

    pub fn call_bound(&mut self, frame: &mut Frame, bound: Bound, passed: &[Argument]) -> Outcome<Held> {
        let register = frame.registers.len();
        frame.registers.push(Held::Call(Box::new(bound)));
        let result = self.call(frame, &Operand::Register(register), passed);
        frame.registers.truncate(register);

        result
    }
}
