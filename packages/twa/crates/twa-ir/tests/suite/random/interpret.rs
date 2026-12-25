use super::number::Numbers;
use super::snapshots::{Frame, Snapshots};
use super::value::{ABSENT, MARK, Real, Thing};
use crate::program::Program;
use std::collections::{BTreeMap, HashMap};
use twa_ir::graph::{BlockId, Constant, End, FunctionId, Instruction, Key, Nothing, Operand, Place, Reach, Site, Step};
use twa_ir::values::Entry;

pub const SIZE: usize = 100;

pub enum Stop {
    Raised(Real),
    End,
}

pub type Run<T> = Result<T, Stop>;

pub enum Coroutine {
    Waiting(FunctionId, Vec<Real>),
    Running,
    Done(Result<Real, Real>),
}

pub struct Interpreter<'a> {
    pub program: &'a Program,
    pub snapshots: &'a Snapshots,
    pub numbers: Numbers,
    pub things: Vec<Thing>,
    pub coroutines: BTreeMap<usize, Coroutine>,
    pub globals: HashMap<String, usize>,
    pub outside: Vec<Real>,
    pub budget: usize,
    pub depth: usize,
    pub is_refused: bool,
    pub removes: bool,
    pub hidden: usize,
}

impl Interpreter<'_> {
    pub fn start(&mut self, entry: &Entry) {
        let flow = self.thing(None, "Flow");
        let mut arguments: Vec<_> = entry.arguments.iter().map(|_| self.any()).collect();
        if let Some(first) = arguments.first_mut().filter(|_| self.numbers.is_one_of(2)) {
            *first = Real::Constant(Constant::text(MARK));
        }
        self.outside.push(Real::Object(flow));
        self.outside.extend(arguments.iter().filter(|value| value.thing().is_some()).cloned());
        let slots = self.slots(entry.function, Some(Real::Object(flow)), &[], arguments);
        let _ = self.run(entry.function, slots);
    }

    pub fn thing(&mut self, site: Option<Site>, class: &str) -> usize {
        let site = site.filter(|_| self.hidden == 0);
        let is_outside = site.is_none_or(|site| self.snapshots.is_outside(site));
        self.things.push(Thing { site, is_outside, class: class.into(), fields: BTreeMap::new() });

        self.things.len() - 1
    }

    pub fn slots(&self, function: FunctionId, receiver: Option<Real>, captures: &[Real], arguments: Vec<Real>) -> Vec<Real> {
        let routine = &self.program.routines[&function];
        let mut slots = vec![ABSENT; routine.slots.len()];
        if let (Some(slot), Some(receiver)) = (routine.receiver, receiver) {
            slots[slot] = receiver;
        }
        for (parameter, value) in routine.captures.iter().zip(captures.iter().cloned()).chain(routine.parameters.iter().zip(arguments)) {
            slots[parameter.slot] = value;
        }

        slots
    }

    pub fn run(&mut self, function: FunctionId, slots: Vec<Real>) -> Run<Real> {
        if self.depth > 12 {
            return Err(Stop::End);
        }
        self.depth += 1;
        let removes = std::mem::take(&mut self.removes);
        let hidden = self.hidden;
        let result = self.body(function, slots);
        let is_hidden = self.snapshots.is_left_out(function) || self.hidden > 0;
        self.hidden = hidden;
        self.removes = removes;
        self.depth -= 1;

        result.map(|value| if is_hidden && value == ABSENT { Real::Constant(Constant::Null) } else { value })
    }

    fn body(&mut self, function: FunctionId, slots: Vec<Real>) -> Run<Real> {
        let mut frame = Frame { slots, ..Frame::default() };
        let own = self.snapshots.contexts.iter().filter(|(_, own)| **own == function).map(|(context, _)| *context);
        let checks: Vec<_> = own.map(|context| (context, self.snapshots.check(context, 0, 0, &frame, &self.things, self.program))).collect();
        let mut contexts: Vec<_> = checks.iter().filter(|(_, check)| check.is_ok()).map(|(context, _)| *context).collect();
        assert!(self.snapshots.has_left_out() || !contexts.is_empty(), "no context has the call of {function:?}: {checks:?}");
        self.hidden += usize::from(self.snapshots.is_left_out(function) || contexts.is_empty());
        let is_checked = self.hidden == 0;
        let routine = self.program.routines[&function].clone();
        let mut current = 0;
        loop {
            let block = &routine.blocks[current];
            let mut check = |interpreter: &Self, frame: &Frame, step| {
                if is_checked {
                    interpreter.check(&mut contexts, function, (current, step), frame);
                }
            };
            let mut raised = None;
            for (index, step) in block.steps.iter().enumerate() {
                check(self, &frame, index);
                self.budget = self.budget.checked_sub(1).ok_or(Stop::End)?;
                let short = |number: usize| u32::try_from(number).unwrap();
                let site = Site { function, block: short(current), step: short(index), part: 0 };
                match self.step(step, site, &mut frame) {
                    Ok(value) if value.size() > SIZE => return Err(Stop::End),
                    Ok(value) => drop(step.into.map(|into| frame.registers.insert(into, value))),
                    Err(Stop::Raised(error)) => raised = Some(error),
                    Err(Stop::End) => return Err(Stop::End),
                }
                if raised.is_some() {
                    break;
                }
            }
            let next = match raised {
                Some(error) => Err(Stop::Raised(error)),
                None => {
                    check(self, &frame, block.steps.len());
                    self.budget = self.budget.checked_sub(1).ok_or(Stop::End)?;

                    self.end(&block.end, block.abandon, &mut frame)
                }
            };
            current = match next {
                Ok(Ok(next)) => next,
                Ok(Err(result)) => return Ok(result),
                Err(Stop::End) => return Err(Stop::End),
                Err(Stop::Raised(error)) => {
                    let Some(handler) = block.handler else { return Err(Stop::Raised(error)) };
                    frame.registers.insert(routine.blocks[handler].error.unwrap(), error);

                    handler
                }
            };
        }
    }

    fn end(&mut self, end: &End, abandon: Option<BlockId>, frame: &mut Frame) -> Run<Result<BlockId, Real>> {
        Ok(match end {
            End::Jump(next) => Ok(*next),
            End::Branch { condition, then, otherwise } => Ok(if self.read(condition, frame)? == Real::bool(true) { *then } else { *otherwise }),
            End::Suspend { value, into, next, .. } => {
                let value = self.read(value, frame)?;
                if let Some(abandon) = abandon
                    && self.numbers.is_one_of(4)
                {
                    if !matches!(value, Real::Coroutine(_)) && !self.is_later(&value) {
                        self.outside.push(value);
                    }
                    frame.registers.remove(into);

                    return Ok(Ok(abandon));
                }
                let result = self.wait(&value)?;
                frame.registers.insert(*into, result);

                Ok(*next)
            }
            End::Return(value) => Err(self.read(value, frame)?),
            End::Throw(value) => {
                let value = self.read(value, frame)?;

                return Err(if matches!(value, Real::Object(_)) { Stop::Raised(value) } else { Stop::End });
            }
            End::Exit(_) => return Err(Stop::End),
        })
    }

    pub fn read(&mut self, operand: &Operand, frame: &Frame) -> Run<Real> {
        match operand {
            Operand::Register(register) => Ok(frame.registers.get(register).cloned().unwrap_or(ABSENT)),
            Operand::Slot(slot) => self.dereference(frame.slots[*slot].clone()),
            Operand::Constant(constant) => Ok(Real::Constant(constant.clone())),
            Operand::Function(function) => Ok(Real::Function(*function)),
        }
    }

    pub fn dereference(&self, value: Real) -> Run<Real> {
        let mut value = value;
        for _ in 0..4 {
            let Real::Cell(id) = value else { return Ok(value) };
            value = self.things[id].fields.get(&Key::Content).cloned().unwrap_or(ABSENT);
        }

        if matches!(value, Real::Cell(_)) { Err(Stop::End) } else { Ok(value) }
    }

    fn step(&mut self, step: &Step<Nothing>, site: Site, frame: &mut Frame) -> Run<Real> {
        match &step.instruction {
            Instruction::Load(place, row) => {
                let value = self.load(place, frame)?;

                self.compute(row, vec![value], site)
            }
            Instruction::Store(place, value) => {
                let value = self.read(value, frame)?;

                self.change(place, frame, site, &mut |_, old| Self::assigned(old, value.clone()))
            }
            Instruction::Refer(place) => self.change(place, frame, site, &mut |interpreter, old| interpreter.referred(old, site)),
            Instruction::Bind(place, cell) => {
                let cell = self.read(cell, frame)?;

                self.change(place, frame, site, &mut |_, _| super::place::New::Replace(cell.clone()))
            }
            Instruction::Unset(place) => {
                self.removes = true;
                let result = self.change(place, frame, site, &mut |_, _| super::place::New::Remove);
                self.removes = false;

                result
            }
            Instruction::Compute(row, operands) => {
                let operands: Run<Vec<_>> = operands.iter().map(|operand| self.read(operand, frame)).collect();

                self.compute(row, operands?, site)
            }
            Instruction::New(creation) => self.create(creation, site, frame),
            Instruction::Call(target, arguments) => {
                let target = self.read(target, frame)?;

                self.call(&target, arguments, site, frame)
            }
            Instruction::Unknown { reach, .. } => self.unknown_step(reach, site, frame),
            Instruction::Late(late) => match *late {},
        }
    }

    fn unknown_step(&mut self, reach: &Reach<Nothing>, site: Site, frame: &mut Frame) -> Run<Real> {
        match reach {
            Reach::Nothing => Ok(self.any()),
            Reach::Values(values) => {
                let values: Run<Vec<_>> = values.iter().map(|value| self.read(value, frame)).collect();

                self.unknown(values?)
            }
            Reach::Places(values, places) => {
                let values: Run<Vec<_>> = values.iter().map(|value| self.read(value, frame)).collect();
                for place in places {
                    if self.numbers.is_one_of(2) {
                        let cell = self.change(place, frame, site, &mut |interpreter, old| interpreter.referred(old, site))?;
                        self.outside.push(cell);
                    }
                }

                self.unknown(values?)
            }
            Reach::Frame => {
                for slot in 1..frame.slots.len() {
                    if self.numbers.is_one_of(3) {
                        let cell = self.change(&Place::slot(slot), frame, site, &mut |interpreter, old| interpreter.referred(old, site))?;
                        self.outside.push(cell);
                    }
                }
                let result = self.unknown(frame.slots.clone())?;
                for slot in 1..frame.slots.len() {
                    if self.numbers.is_one_of(3) {
                        frame.slots[slot] = self.any();
                    }
                }

                Ok(result)
            }
        }
    }
}
