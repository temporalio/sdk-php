use super::graph::Bond;
use super::{Finding, Result};
use crate::engine::frame::{Frame, Held};
use crate::engine::{Engine, Outcome};
use crate::value::{Name, Value, cell};
use std::rc::Rc;
use twa_ir::graph::{Argument, Constant, Creation, Operand};
use twa_ir::values::CONSTANT;
use twa_php::bind::Global;
use twa_php::language::{Mode, Operator};
use twa_php::late::{Base, Callee, Instruction, Late, LatePlace, Place, Step};

fn changes_error_handler(step: &Step) -> bool {
    let Instruction::Store(place, _) = &step.instruction else { return false };

    matches!(&place.base, Base::Global(name) if matches!(Global::of(name), Some(Global::ErrorHandler)))
}

const NOT_REACHED: &str = "a step that the graph does not reach";
const ACCESS: &str = "Access";
const NO_CONTEXT: &str = "no context for this call";

impl Engine<'_> {
    pub fn bound_step(&mut self, frame: &mut Frame, bond: &Rc<Bond>, step: &Step) -> Outcome<Held> {
        let Some(form) = form(step) else { return self.ready_step(frame, bond, step) };
        let Some(context) = self.context(frame, bond) else {
            self.find(form, Result::Hole, step.line, NO_CONTEXT);

            return self.late_fallback(frame, step);
        };
        let place = (context, frame.block, frame.step);
        let graph = self.bound.graph.clone().expect("the graph of the run");
        let Some(steps) = graph.steps.get(&place) else {
            self.find(form, Result::Hole, step.line, NOT_REACHED);

            return self.late_fallback(frame, step);
        };
        let reason = steps.iter().find_map(|step| if let Instruction::Unknown { reason, .. } = &step.instruction { Some(&**reason) } else { None });
        if let Some(reason) = reason {
            self.find(form, Result::Unknown, step.line, reason);
            self.bound.unknown_steps += 1;
            let result = self.late_fallback(frame, step);
            self.bound.unknown_steps -= 1;

            return result;
        }
        let ends_in_check = steps.last().is_some_and(|step| typed(step).is_some()) && !matches!(step.instruction, Instruction::Late(Late::Result(_)));
        if ends_in_check || self.is_kept(frame, step) || steps.iter().any(changes_error_handler) {
            return self.late_fallback(frame, step);
        }
        self.find(form, Result::Known, step.line, "");
        if let Some(operands) = steps.iter().find_map(throwable) {
            let held = self.late_fallback(frame, step)?;
            for part in steps.iter().take_while(|step| throwable(step).is_none()) {
                let value = self.part_step(frame, part)?;
                keep(frame, part, value);
            }
            self.check_error(frame, &held.value(), operands, step.line)?;
            frame.registers.truncate(frame.routine.registers);

            return Ok(held);
        }
        self.bound.is_compiled_call =
            matches!(&step.instruction, Instruction::Late(Late::Call(called)) if matches!(&called.callee, Callee::Function(names) if names.len() == 1));
        self.bound.is_forwarded =
            matches!(called(&step.instruction), Some(Callee::Function(names)) if names.iter().any(|name| name.starts_with("call_user_func")));
        self.bound.name = method_name(&step.instruction);
        self.bound.is_copy = matches!(step.instruction, Instruction::Late(Late::Clone(_)));
        let mut last = Held::Empty;
        let mut created = vec![];
        let is_result = matches!(step.instruction, Instruction::Late(Late::Result(_)));
        let source = step;
        for (part, step) in steps.iter().enumerate() {
            if self.is_refused_key(frame, step)? {
                return self.late_fallback(frame, source);
            }
            if let (true, Some(value)) = (is_result, typed(step)) {
                let held = self.held(frame, value)?;
                last = self.returned(frame, held)?;
                continue;
            }
            let is_object = matches!(step.instruction, Instruction::New(Creation::Object { .. }));
            self.bound.entering = graph.calls.get(&place).cloned().unwrap_or_default();
            self.bound.at = Some((place, part));
            last = self.part_step(frame, step)?;
            if let Instruction::New(_) = &step.instruction {
                self.watch_birth(bond.function, place, part, &last);
            }
            if let (true, Value::Object(object)) = (is_object, last.value()) {
                created.push(object);
            }
            keep(frame, step, last.clone());
        }
        frame.registers.truncate(frame.routine.registers);
        self.bound.written.clear();
        if let (Instruction::Late(Late::Callable(_)), Held::Call(bound)) = (&step.instruction, &last) {
            last = Held::Value(self.closure_from((**bound).clone())?);
        }
        for object in created {
            object.is_destructed.set(false);
            object.reopened.take();
        }

        Ok(last)
    }

    fn ready_step(&mut self, frame: &mut Frame, bond: &Rc<Bond>, step: &Step) -> Outcome<Held> {
        let (Some(context), Some(graph)) = (self.context(frame, bond), self.bound.graph.clone()) else { return self.known_step(frame, step) };
        let place = (context, frame.block, frame.step);
        let steps = graph.steps.get(&place);
        if steps.is_none() {
            self.find("a plain step", Result::Hole, step.line, NOT_REACHED);
        }
        self.bound.entering = graph.calls.get(&place).cloned().unwrap_or_default();
        self.bound.at = Some((place, 0));
        let held = self.known_step(frame, step)?;
        if let Instruction::New(_) = &step.instruction {
            self.watch_birth(bond.function, place, 0, &held);
        }
        if let Some(constant) = steps.and_then(|steps| decided(steps)) {
            let wanted = self.operand(frame, constant)?;
            if !self.is_identical(&held.value(), &wanted)? {
                self.find("a plain step", Result::Hole, step.line, "a different value than the decided one");
            }
        }

        Ok(held)
    }

    fn check_error(&mut self, frame: &Frame, error: &Value, operands: &[Operand], line: u32) -> Outcome<()> {
        let Value::Object(object) = error else { return Ok(()) };
        for (name, operand) in ["message", "previous", "code"].into_iter().zip(&operands[1..]) {
            let (own, value) = (self.field(object, name), self.operand(frame, operand)?);
            if !self.is_identical(&own, &value)? {
                self.find("Call", Result::Hole, line, format!("a different {name} of an error"));
            }
        }

        Ok(())
    }

    fn is_refused_key(&mut self, frame: &Frame, step: &Step) -> Outcome<bool> {
        match &step.instruction {
            Instruction::Compute(row, operands) if Operator::of(row) == Some(Operator::Offset) => {
                let key = match &operands[0] {
                    Operand::Slot(slot) => self.load(frame, &Place::slot(*slot), Mode::Raw)?.value(),
                    operand => self.operand(frame, operand)?,
                };

                Ok(matches!(key, Value::Array(_) | Value::Object(_)))
            }
            _ => Ok(false),
        }
    }

    fn is_kept(&self, frame: &Frame, step: &Step) -> bool {
        let is_iterator = |operand: &&Operand| match operand {
            Operand::Register(register) => matches!(frame.registers[*register], Held::Iterator(_)),
            _ => false,
        };

        matches!(step.instruction, Instruction::Late(Late::Declare(..))) || step.instruction.operands().iter().any(is_iterator)
    }

    pub fn find(&mut self, form: &'static str, result: Result, line: u32, reason: impl Into<String>) {
        if self.bound.unknown_steps == 0 || result != Result::Hole {
            self.bound.findings.push(Finding { form, result, line, reason: reason.into() });
        }
    }

    fn part_step(&mut self, frame: &mut Frame, step: &Step) -> Outcome<Held> {
        if let Instruction::Refer(Place { base: Base::Value(value), links }) = &step.instruction
            && links.is_empty()
        {
            let held = self.held(frame, value)?;

            return Ok(if let Held::Cell(_) = held { held } else { Held::Cell(cell(held.into_value())) });
        }

        self.known_step(frame, step)
    }

    fn known_step(&mut self, frame: &mut Frame, step: &Step) -> Outcome<Held> {
        match &step.instruction {
            Instruction::Call(_, arguments) => self.keep_callables(frame, arguments.iter().map(Argument::operand))?,
            Instruction::Compute(_, operands) => self.keep_callables(frame, operands.iter())?,
            _ => {}
        }
        match &step.instruction {
            Instruction::New(creation) => self.new_known(frame, creation),
            Instruction::Call(target, arguments) => self.call_known(frame, target, arguments),
            Instruction::Compute(row, operands) => {
                let at = self.bound.at.take();

                self.compute_watched(frame, row, operands, at)
            }
            Instruction::Load(place, row) if Operator::of(row) == Some(Operator::Copy) => self.field_of(frame, place),
            Instruction::Load(place, _) | Instruction::Store(place, _) if matches!(place.base, Base::Global(_)) => self.global_step(frame, step, place),
            _ => self.run_step(frame, step),
        }
    }
}

fn keep(frame: &mut Frame, step: &Step, value: Held) {
    let Some(into) = step.into else { return };
    if frame.registers.len() <= into {
        frame.registers.resize_with(into + 1, Held::default);
    }
    frame.registers[into] = value;
}

fn method_name(instruction: &Instruction) -> Option<Name> {
    match called(instruction)? {
        Callee::Method { name: Operand::Constant(Constant::Text(name)), .. }
        | Callee::ClassMethod { name: Operand::Constant(Constant::Text(name)), .. }
        | Callee::Above { name: Operand::Constant(Constant::Text(name)), .. } => Some(String::from_utf8_lossy(name).into()),
        _ => None,
    }
}

fn called(instruction: &Instruction) -> Option<&Callee> {
    match instruction {
        Instruction::Late(Late::Call(called)) => Some(&called.callee),
        Instruction::Late(Late::Prepare(callee)) => Some(callee),
        _ => None,
    }
}

fn throwable(step: &Step) -> Option<&[Operand]> {
    match &step.instruction {
        Instruction::Compute(row, operands) if Operator::of(row) == Some(Operator::Throwable) => Some(operands),
        _ => None,
    }
}

fn decided(steps: &[Step]) -> Option<&Operand> {
    match steps {
        [Step { instruction: Instruction::Compute(row, operands), .. }] if &*row.name == CONSTANT => operands.first(),
        _ => None,
    }
}

fn typed(step: &Step) -> Option<&Operand> {
    match &step.instruction {
        Instruction::Compute(row, operands) if matches!(Operator::of(row), Some(Operator::Typed | Operator::Converted)) => operands.first(),
        _ => None,
    }
}

fn form(step: &Step) -> Option<&'static str> {
    let is_late = |place: &&Place| matches!(place.base, Base::Late(_));
    match &step.instruction {
        Instruction::Late(late) => Some(match late {
            Late::Prepare(_) => "Prepare",
            Late::Pass { .. } | Late::Give(_) => "Pass",
            Late::Call(_) => "Call",
            Late::Constant(_) => "Constant",
            Late::ClassConstant { .. } => "ClassConstant",
            Late::InstanceOf(..) => "InstanceOf",
            Late::Callable(_) => "Callable",
            Late::Iterate(..) => "Iterate",
            Late::Declare(..) => "Declare",
            Late::Evaluate(..) => "Evaluate",
            Late::Result(_) => "Result",
            Late::Clone(_) => "Clone",
            Late::Access { .. } => ACCESS,
        }),
        instruction => instruction.places().into_iter().find(|place| is_late(place) || !place.links.is_empty()).map(|place| match &place.base {
            Base::Late(LatePlace::ClassField { .. }) => "a static property",
            Base::Late(LatePlace::Permanent(_)) => "a static variable",
            Base::Late(_) => "a variable with a late name",
            _ => ACCESS,
        }),
    }
}
