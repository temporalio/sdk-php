use super::generate::{Generator, SLOTS};
use crate::program::{field, text};
use crate::rows;
use std::rc::Rc;
use twa_ir::graph::{Argument, Base, Creation, FunctionId, Instruction, Link, Nothing, Operand, Place, Reach, Row};

impl Generator<'_> {
    pub fn constant(&mut self) -> Operand {
        match self.numbers.below(7) {
            0 => Operand::NULL,
            1 => Operand::bool(true),
            2 => Operand::bool(false),
            3 => text("x"),
            4 => text("y"),
            _ => Operand::int(i64::try_from(self.numbers.below(12)).unwrap() - 1),
        }
    }

    pub fn operand(&mut self) -> Operand {
        match self.numbers.below(8) {
            0..=3 if !self.written.is_empty() => Operand::Register(*self.numbers.pick(&self.written)),
            0..=5 => Operand::Slot(self.numbers.below(SLOTS.len())),
            6 if self.body.routine.registers > 0 && self.numbers.is_one_of(3) => self.any_register(),
            _ => self.constant(),
        }
    }

    pub fn any_register(&mut self) -> Operand {
        let register = self.numbers.below(self.body.routine.registers);
        let is_cell = self
            .body
            .routine
            .blocks
            .iter()
            .flat_map(|block| &block.steps)
            .any(|step| step.into == Some(register) && matches!(step.instruction, Instruction::Refer(_) | Instruction::Bind(..) | Instruction::Unset(_)));

        if is_cell { Operand::NULL } else { Operand::Register(register) }
    }

    fn key(&mut self) -> Operand {
        match self.numbers.below(5) {
            0 => self.operand(),
            1 => Operand::int(0),
            2 => Operand::int(1),
            3 => text("x"),
            _ => text("y"),
        }
    }

    fn mode(&mut self) -> Rc<Row> {
        match self.numbers.below(9) {
            0..=2 => rows::raw(),
            3 => rows::strict(),
            4 => rows::careful(),
            _ => rows::value(),
        }
    }

    fn place(&mut self, can_append: bool) -> Place<Nothing> {
        if self.has_constructors && self.numbers.is_one_of(3) {
            return field(0, self.numbers.pick(&["x", "y"]));
        }
        let base = match self.numbers.below(9) {
            0 => Base::Global("counter".into()),
            1 => Base::Value(self.operand()),
            2 if !self.cells.is_empty() => Base::Value(Operand::Register(*self.numbers.pick(&self.cells))),
            _ => Base::Slot(self.numbers.below(SLOTS.len())),
        };
        let mut place = Place::from(base);
        for _ in 0..[0, 0, 1, 1, 2][self.numbers.below(5)] {
            place = place.with(match self.numbers.below(7) {
                0..=2 => Link::Index(self.key()),
                3 if can_append => Link::Append,
                _ => Link::Field(text(self.numbers.pick(&["x", "y"]))),
            });
        }

        place
    }

    fn object(&mut self) -> Creation {
        Creation::Object { class: (*self.numbers.pick(&["A", "B"])).into(), fields: vec![("x".into(), self.operand()), ("y".into(), Operand::NULL)] }
    }

    fn method_of(owner: Operand) -> Creation {
        Creation::Method { owner, targets: vec![("A".into(), FunctionId(3)), ("B".into(), FunctionId(4))] }
    }

    fn construct(&mut self) {
        let creation = self.object();
        self.emit(Instruction::New(creation));
        let object = Operand::Register(self.body.routine.registers - 1);
        if self.numbers.is_one_of(4) {
            let (place, value) = (Place::value(object.clone()).with(Link::Field(text("x"))), self.operand());
            self.emit(Instruction::Store(place, value));
        }
        self.emit(Instruction::New(Self::method_of(object)));
        let (method, arguments) = (Operand::Register(self.body.routine.registers - 1), vec![Argument::Value(self.operand())]);
        self.emit(Instruction::Call(method, arguments));
    }

    fn creation(&mut self) -> Creation {
        match self.numbers.below(4) {
            0 | 1 => self.object(),
            2 => {
                let function = 1 + self.numbers.below(2);
                let captured = match self.cells.last() {
                    Some(cell) if self.numbers.is_one_of(2) => Operand::Register(*cell),
                    _ => self.operand(),
                };

                Creation::Closure { function: FunctionId(u32::try_from(function).unwrap()), captures: vec![captured] }
            }
            _ => Self::method_of(self.operand()),
        }
    }

    fn call(&mut self) -> Instruction<Nothing> {
        let target = match self.numbers.below(3) {
            0 => self.operand(),
            1 => {
                let creation = self.creation();
                self.emit(Instruction::New(creation));

                self.written.last().map_or(Operand::NULL, |register| Operand::Register(*register))
            }
            _ => Operand::Function(FunctionId(u32::try_from([0, 3, 4, 5][self.numbers.below(4)]).unwrap())),
        };
        let mut arguments = vec![];
        for _ in 0..self.numbers.below(4) {
            arguments.push(match self.numbers.below(7) {
                0 => Argument::Named((*self.numbers.pick(&["second", "third"])).into(), self.operand()),
                1 => Argument::Spread(self.operand()),
                2 if !self.cells.is_empty() => Argument::Value(Operand::Register(*self.numbers.pick(&self.cells))),
                _ => Argument::Value(self.operand()),
            });
        }

        Instruction::Call(target, arguments)
    }

    fn compute(&mut self) -> Instruction<Nothing> {
        let (first, second) = (self.operand(), self.operand());
        match self.numbers.below(22) {
            0..=2 => Instruction::Compute(rows::same(), vec![first, second]),
            3 => Instruction::Compute(rows::not_same(), vec![first, second]),
            4 => Instruction::Compute(rows::less(), vec![first, second]),
            5 => Instruction::Compute(rows::add(), vec![first, second]),
            6 | 7 => Instruction::Compute(rows::list(), vec![first, second]),
            8 => {
                let (key, other) = (self.key(), self.key());

                Instruction::Compute(rows::map(), vec![key, first, other, second])
            }
            9 => {
                let key = self.key();

                Instruction::Compute(rows::item(), vec![first, key])
            }
            10 => Instruction::Compute(rows::not(), vec![first]),
            11 => Instruction::Compute(rows::truth(), vec![first]),
            12 => Instruction::Compute(rows::is_set(), vec![first]),
            13 => Instruction::Compute(rows::element_of(), vec![first, second]),
            14 => Instruction::Compute(rows::random(), vec![]),
            15 => Instruction::Compute(rows::unknown(), vec![first, second]),
            16 => Instruction::Compute(rows::each(), vec![first, second]),
            17 => Instruction::Compute(rows::activity(), vec![first]),
            18 => Instruction::Compute(rows::is_int(), vec![first]),
            19 | 20 => Instruction::Compute(rows::peek(), vec![first]),
            _ => Instruction::Compute(rows::value(), vec![first]),
        }
    }

    pub fn step(&mut self) {
        if let Some(last) = self.last.clone().filter(|_| self.numbers.is_one_of(4)) {
            return self.emit(last);
        }
        if self.has_constructors && self.numbers.is_one_of(5) {
            return self.construct();
        }
        let instruction = match self.numbers.below(20) {
            0..=3 => Instruction::Load(self.place(false), self.mode()),
            4..=7 => {
                let value = self.operand();

                Instruction::Store(self.place(true), value)
            }
            8 | 9 => Instruction::Refer(self.place(true)),
            10 if !self.cells.is_empty() => {
                let cell = *self.numbers.pick(&self.cells);

                Instruction::Bind(self.place(true), Operand::Register(cell))
            }
            11 => Instruction::Unset(self.place(false)),
            12 | 13 => Instruction::New(self.creation()),
            14 | 15 => self.call(),
            16 if self.numbers.is_one_of(3) => {
                let reach = match self.numbers.below(4) {
                    0 => Reach::Nothing,
                    1 => Reach::Values(vec![self.operand()]),
                    2 => Reach::Places(vec![self.operand()], vec![self.place(true), self.place(true)]),
                    _ => Reach::Frame,
                };

                Instruction::Unknown { kind: "test".into(), reason: "test".into(), reach }
            }
            _ => self.compute(),
        };
        if matches!(instruction, Instruction::Load(..) | Instruction::Compute(..)) && self.numbers.is_one_of(2) {
            self.last = Some(instruction.clone());
        }
        self.emit(instruction);
    }
}
