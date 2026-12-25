use super::arrays::{self, Literal};
use super::assigned::{self, Slots};
use super::calls::Calls;
use super::scope::Place as Scope;
use super::written::{self, Names, own_field};
use crate::bind::Bind;
use crate::declaration::Shape;
use crate::language::{Mode, Operator};
use crate::late::{Base, Called, Callee, Given, Instruction, Late, Passed, Place, Routine, Step};
use std::collections::{HashMap, HashSet};
use twa_ir::graph::{Argument, BlockId, Creation, End, Line, Link, Operand, Reach, Register, Slot};

pub(super) struct Passes<'b, 'i> {
    bind: &'b Bind<'i>,
    place: Scope,
    calls: Calls,
    arrays: HashSet<Register>,
    unknown_keys: HashSet<Register>,
    kept: HashMap<Register, Operand>,
    fixed: HashSet<Register>,
    open: Vec<Literal>,
    registers: Register,
    receiver: Option<Slot>,
    this: Option<Slot>,
    assigned: Slots,
    written: Names,
    steps: Vec<Step>,
}

impl<'b, 'i> Passes<'b, 'i> {
    pub fn new(bind: &'b Bind<'i>, place: Scope) -> Self {
        let (calls, arrays, unknown_keys, kept, fixed, assigned, written) = Default::default();

        Self { bind, place, calls, arrays, unknown_keys, kept, fixed, open: vec![], registers: 0, receiver: None, this: None, assigned, written, steps: vec![] }
    }

    pub fn run(mut self, source: &Routine) -> Routine {
        let mut routine = source.clone();
        let is_this = |slot: &Slot| &*source.slots[*slot] == "this";
        self.calls = Calls::of(source);
        self.arrays = arrays::literals(source);
        self.unknown_keys = arrays::with_unknown_keys(source);
        self.registers = source.registers;
        for parameter in routine.captures.iter_mut().chain(&mut routine.parameters) {
            parameter.default = parameter.default.map(|default| self.place.inner(self.bind, default));
        }
        self.this = (0..source.slots.len()).find(is_this);
        if self.place.has_object {
            self.receiver = source.receiver.or_else(|| source.captures.iter().map(|capture| capture.slot).find(is_this));
        }
        let before = assigned::before(source).into_iter().zip(written::before(source, self.this));
        for (id, (block, (assigned, written))) in routine.blocks.iter_mut().zip(before).enumerate() {
            (self.assigned, self.written) = (assigned, written);
            let steps = std::mem::take(&mut block.steps);
            for (position, step) in steps.iter().enumerate() {
                if self.is_early(&step.instruction, (id, position)) {
                    self.push(step.into, early(), step.line);
                } else {
                    self.step(step, &steps[position + 1..]);
                }
                assigned::run(&mut self.assigned, &step.instruction);
                written::run(&mut self.written, &step.instruction, self.this);
            }
            self.end(&mut block.end, block.line);
            block.steps = std::mem::take(&mut self.steps);
        }
        routine.registers = self.registers;

        routine
    }

    fn is_early(&self, instruction: &Instruction, place: (BlockId, usize)) -> bool {
        let Instruction::Late(Late::Constant(names)) = instruction else { return false };

        self.place.shape == Some(Shape::Main) && self.bind.index.is_defined_later(self.place.function, place, names)
    }

    fn step(&mut self, step: &Step, later: &[Step]) {
        let Step { into, instruction, line } = step;
        if let Some((array, index, value)) = arrays::item(instruction).filter(|(array, ..)| self.arrays.contains(array)) {
            return self.item(array, index, value, *line);
        }
        match (instruction, *into) {
            (_, Some(into)) if arrays::is_empty_array(instruction) => match Literal::of(into, later) {
                Some(literal) => self.open.push(literal),
                None => self.push(Some(into), instruction.clone(), *line),
            },
            (Instruction::Late(Late::Prepare(callee)), Some(into)) => self.prepare(into, callee, *line),
            (Instruction::Late(Late::Pass { target, position, name, passed }), Some(into)) => match (passed, self.callee(target)) {
                (Passed::Place(place), Some(callee)) => {
                    let mut place = place.clone();
                    self.place.base(&mut place.base);
                    self.keep_receiver(&mut place, *line);
                    let given = Given { callee, position: *position, name: name.clone(), place };
                    self.push(Some(into), Late::Give(Box::new(given)).into(), *line);
                }
                (Passed::Value(value), _) => {
                    let value = self.frozen(value, *line);
                    self.kept.insert(into, value);
                    self.fixed.insert(into);
                }
                (Passed::Result(value) | Passed::Temporary(value) | Passed::Spread(value), _) => {
                    let value = self.frozen(value, *line);
                    self.kept.insert(into, value);
                }
                (Passed::Place(_), None) => self.push(Some(into), instruction.clone(), *line),
            },
            (Instruction::Call(target, arguments), _) => match self.callee(target) {
                Some(callee) => self.call(*into, callee, arguments, *line),
                None => self.push(*into, instruction.clone(), *line),
            },
            _ => {
                let instruction = self.instruction(instruction, *line);
                self.push(*into, self.accessed(instruction), *line);
            }
        }
    }

    fn push(&mut self, into: Option<Register>, instruction: Instruction, line: Line) {
        let instruction = if self.needs_object(&instruction) { no_object() } else { instruction };
        self.steps.push(Step { into, instruction, line });
    }

    fn needs_object(&self, instruction: &Instruction) -> bool {
        let is_quiet = match instruction {
            Instruction::New(Creation::Closure { .. }) => true,
            Instruction::Load(_, row) => Mode::of(row) == Some(Mode::Exists),
            _ => false,
        };
        let is_base = |place: &&Place| matches!(place.base, Base::Slot(slot) if self.is_empty(&Operand::Slot(slot)));

        !is_quiet && (instruction.places().iter().any(is_base) || instruction.operands().into_iter().any(|operand| self.is_empty(operand)))
    }

    fn is_empty(&self, operand: &Operand) -> bool {
        matches!(operand, Operand::Slot(slot) if !self.place.has_object && self.this == Some(*slot))
    }

    fn frozen(&mut self, value: &Operand, line: Line) -> Operand {
        let value = self.own(value);
        if !matches!(value, Operand::Slot(_)) {
            return value;
        }
        if self.is_open(&value) {
            return self.read(&value, line);
        }

        self.emit(Instruction::Compute(Operator::Copy.row(), vec![value]), line)
    }

    fn read(&mut self, value: &Operand, line: Line) -> Operand {
        match self.own(value) {
            Operand::Slot(slot) if self.is_open(value) => self.emit(Instruction::Load(Place::slot(slot), Mode::Value.row()), line),
            value => value,
        }
    }

    fn is_open(&self, value: &Operand) -> bool {
        matches!(value, Operand::Slot(slot) if !self.assigned.contains(slot) && self.this != Some(*slot))
    }

    fn emit(&mut self, instruction: Instruction, line: Line) -> Operand {
        let into = self.registers;
        self.registers += 1;
        self.push(Some(into), instruction, line);

        Operand::Register(into)
    }

    fn own(&self, value: &Operand) -> Operand {
        let mut value = value.clone();
        self.place.operand(self.bind, &mut value);

        value
    }

    fn callee(&self, target: &Operand) -> Option<Callee> {
        let mut callee = self.calls.callee(target)?.clone();
        self.place.callee(&mut callee, self.receiver);

        Some(callee)
    }

    fn prepare(&mut self, into: Register, callee: &Callee, line: Line) {
        let mut callee = callee.clone();
        if let Callee::Method { receiver: value, .. } | Callee::Value(value) = &mut callee {
            *value = self.frozen(value, line);
        }
        self.calls.callees.insert(into, callee);
        if self.calls.callables.contains(&into) {
            let callee = self.callee(&Operand::Register(into)).expect("the callee of the register");
            self.push(Some(into), Late::Prepare(callee).into(), line);
        }
    }

    fn call(&mut self, into: Option<Register>, callee: Callee, given: &[Argument], line: Line) {
        let mut places = vec![];
        let mut arguments = vec![];
        let mut fixed = vec![];
        for (position, argument) in given.iter().enumerate() {
            let mut value = self.read(argument.operand(), line);
            if let Operand::Register(register) = value {
                places.extend(self.calls.places.get(&register).map(|place| (position, place.clone())));
                if self.fixed.contains(&register) {
                    fixed.push(position);
                }
                value = self.kept.get(&register).cloned().unwrap_or(value);
            }
            arguments.push(match argument {
                Argument::Value(_) => Argument::Value(value),
                Argument::Named(name, _) => Argument::Named(name.clone(), value),
                Argument::Spread(_) => Argument::Spread(value),
            });
        }
        places.iter_mut().for_each(|(_, place)| self.place.base(&mut place.base));
        self.push(into, Late::Call(Box::new(Called { callee, arguments, places, fixed, is_weak: false })).into(), line);
    }

    fn item(&mut self, array: Register, index: Option<&Operand>, value: &Operand, line: Line) {
        let value = self.frozen(value, line);
        if let Some(position) = self.open.iter().position(|literal| literal.array == array) {
            if self.open[position].add(index, value) {
                let literal = self.open.remove(position);
                self.push(Some(array), literal.instruction(), line);
            }

            return;
        }
        let source = Operand::Register(array);
        let instruction = match index {
            Some(index) => Instruction::Compute(Operator::WithElement.row(), vec![source, index.clone(), value]),
            None => Instruction::Compute(Operator::WithLast.row(), vec![source, value, self.has_free_key(array)]),
        };
        self.push(Some(array), instruction, line);
    }

    fn has_free_key(&self, array: Register) -> Operand {
        Operand::bool(self.arrays.contains(&array) && !self.unknown_keys.contains(&array))
    }

    fn instruction(&mut self, instruction: &Instruction, line: Line) -> Instruction {
        let mut instruction = instruction.clone();
        match &mut instruction {
            Instruction::Load(own, _) | Instruction::Unset(own) => self.place(own, line),
            Instruction::Refer(own) => {
                self.place(own, line);
                self.keep_receiver(own, line);
            }
            Instruction::Store(own, value) | Instruction::Bind(own, value) => {
                self.place(own, line);
                *value = self.read(value, line);
            }
            Instruction::Compute(row, values) => {
                values.iter_mut().for_each(|value| *value = self.read(value, line));
                if let (Some(Operator::Spread), Some(Operand::Register(array))) = (Operator::of(row), values.first()) {
                    values.push(self.has_free_key(*array));
                }
            }
            Instruction::New(Creation::Closure { function, captures, .. }) => {
                *function = self.place.inner(self.bind, *function);
                captures.iter_mut().for_each(|value| *value = self.read(value, line));
            }
            Instruction::Late(Late::ClassConstant { class, .. }) => self.place.class(class),
            Instruction::Late(Late::InstanceOf(_, classes)) => classes.iter_mut().for_each(|class| self.place.class(class)),
            Instruction::Late(Late::Iterate(_, Passed::Place(own), _)) => self.place(own, line),
            Instruction::New(_) | Instruction::Call(..) | Instruction::Unknown { .. } | Instruction::Late(_) => {}
        }

        instruction
    }

    fn accessed(&self, instruction: Instruction) -> Instruction {
        match &instruction {
            Instruction::Load(place, _)
            | Instruction::Store(place, _)
            | Instruction::Refer(place)
            | Instruction::Bind(place, _)
            | Instruction::Unset(place)
                if !place.links.is_empty() =>
            {
                let is_first = own_field(place, self.this).is_some_and(|name| !self.written.contains(name));

                Late::Access { instruction: Box::new(instruction), is_first }.into()
            }
            _ => instruction,
        }
    }

    fn place(&mut self, place: &mut Place, line: Line) {
        self.place.base(&mut place.base);
        for link in &mut place.links {
            if let Link::Index(key) = link {
                *key = self.read(key, line);
            }
        }
    }

    fn keep_receiver(&mut self, place: &mut Place, line: Line) {
        if self.place.has_object && place.links.is_empty() && matches!(place.base, Base::Slot(slot) if self.this == Some(slot)) {
            *place = Place::value(self.emit(Instruction::Load(place.clone(), Mode::Value.row()), line));
        }
    }

    fn end(&mut self, end: &mut End, line: Line) {
        match end {
            End::Return(value) if *value == Operand::ABSENT && self.place.shape != Some(Shape::Main) => *value = Operand::NULL,
            End::Branch { condition: value, .. } | End::Return(value) | End::Throw(value) | End::Exit(value) | End::Suspend { value, .. } => {
                *value = if self.is_empty(value) { self.emit(no_object(), line) } else { self.read(value, line) };
            }
            End::Jump(_) => {}
        }
    }
}

fn early() -> Instruction {
    Instruction::Unknown { kind: "ConstantAccess".into(), reason: "a constant before its definition".into(), reach: Reach::Frame }
}

fn no_object() -> Instruction {
    Instruction::Unknown { kind: "Variable".into(), reason: "$this without an object".into(), reach: Reach::Frame }
}
