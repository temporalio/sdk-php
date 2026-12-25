use std::rc::Rc;
use twa_ir::graph::{Argument, BlockId, Creation, End, FunctionId, Line, Link, Name, Operand, Parameter, Passing, Row, Site, Slot};
use twa_ir::values::Language;
use twa_php::bind::{Bind, Made};
use twa_php::index::class::Class;
use twa_php::index::value::Value;
use twa_php::language::Mode;
use twa_php::late::{Block, Called, Callee, Instruction, Late, Place, Routine, Step};

pub const LINE: Line = 0;

pub(super) struct Builder<'b, 'i> {
    pub bind: &'b Bind<'i>,
    parameters: usize,
    slots: Vec<Name>,
    blocks: Vec<Block>,
    steps: Vec<Step>,
    registers: usize,
}

impl<'b, 'i> Builder<'b, 'i> {
    pub fn new(bind: &'b Bind<'i>) -> Self {
        Self { bind, parameters: 0, slots: vec![], blocks: vec![], steps: vec![], registers: 0 }
    }

    pub fn parameter(&mut self, name: &str) -> Operand {
        self.parameters += 1;

        Operand::Slot(self.slot(name))
    }

    pub fn slot(&mut self, name: &str) -> Slot {
        let slot = self.slots.len();
        let is_used = self.slots.iter().any(|own| **own == *name);
        self.slots.push(if is_used { format!("{name}_{slot}").into() } else { name.into() });

        slot
    }

    pub fn object(&mut self, class: &Class) -> Operand {
        let mut fields = vec![];
        for (name, value) in self.bind.fields(class) {
            let value = self.default(class, &name, value);
            fields.push((name, value));
        }

        self.create(class.name(), fields)
    }

    pub fn compute(&mut self, row: Rc<Row>, operands: Vec<Operand>) -> Operand {
        self.emit(Instruction::Compute(row, operands))
    }

    pub fn call(&mut self, receiver: Operand, method: &Name, arguments: Vec<Argument>) -> Operand {
        let callee = Callee::Method { receiver, name: Operand::text(&**method) };

        self.emit(Late::Call(Box::new(Called { callee, arguments, places: vec![], fixed: vec![], is_weak: false })).into())
    }

    pub fn create(&mut self, class: &Name, fields: Vec<(Name, Operand)>) -> Operand {
        self.emit(Instruction::New(Creation::Object { class: class.clone(), fields }))
    }

    pub fn field(&mut self, owner: &Operand, name: &Name) -> Operand {
        let place = Place::value(owner.clone()).with(Link::Field(Operand::text(&**name)));

        self.emit(Instruction::Load(place, Mode::Raw.row()))
    }

    pub fn store(&mut self, slot: Slot, value: Operand) {
        self.steps.push(Step { into: None, instruction: Instruction::Store(Place::slot(slot), value), line: LINE });
    }

    pub fn close(&mut self, end: End) -> BlockId {
        let steps = std::mem::take(&mut self.steps);
        self.blocks.push(Block { steps, end, line: LINE, handler: None, error: None, abandon: None });

        self.blocks.len() - 1
    }

    pub fn next(&self) -> BlockId {
        self.blocks.len()
    }

    pub fn end(&mut self, block: BlockId, end: End) {
        self.blocks[block].end = end;
    }

    pub fn finish(mut self, name: &Name, value: Operand, is_coroutine: bool) -> FunctionId {
        self.give(value, is_coroutine);

        self.bind.add(Made::Routine(Rc::new(self.routine(name, is_coroutine))))
    }

    pub fn share(self, name: &Name, key: Name) -> FunctionId {
        self.bind.add(Made::Shared { key, routine: Rc::new(self.routine(name, false)) })
    }

    fn give(&mut self, value: Operand, is_coroutine: bool) {
        if is_coroutine {
            let into = self.registers;
            self.registers += 1;
            let next = self.next() + 1;
            self.close(End::Suspend { value, key: None, delegates: true, into, next });
            self.close(End::Return(Operand::Register(into)));
        } else {
            self.close(End::Return(value));
        }
    }

    fn routine(self, name: &Name, is_coroutine: bool) -> Routine {
        let parameter = |slot| Parameter { slot, passing: Passing::Value, is_variadic: false, default: None };

        Routine {
            name: name.clone(),
            parameters: (0..self.parameters).map(parameter).collect(),
            slots: self.slots,
            receiver: None,
            captures: vec![],
            is_coroutine,
            registers: self.registers,
            blocks: self.blocks,
        }
    }

    fn default(&mut self, class: &Class, name: &Name, value: Value) -> Operand {
        let property = class.instance_property(name).expect("a property of the class");
        match (value, property.default) {
            (Value::Constant(constant), _) => Operand::Constant(constant),
            (_, Some(function)) => {
                let function = self.bind.add(Made::Scoped { function, scope: property.scope.clone(), called: class.name().clone(), given: None });

                self.emit(Instruction::Call(Operand::Function(function), vec![]))
            }
            (_, None) => Operand::ABSENT,
        }
    }

    fn emit(&mut self, instruction: Instruction) -> Operand {
        let into = self.registers;
        self.registers += 1;
        self.steps.push(Step { into: Some(into), instruction, line: LINE });

        Operand::Register(into)
    }
}

pub fn site(bind: &Bind<'_>, function: FunctionId, class: &Name) -> Site {
    let is_object = |step: &Step| matches!(&step.instruction, Instruction::New(Creation::Object { class: own, .. }) if own == class);
    let step = bind.routine(function).blocks[0].steps.iter().position(is_object).expect("the object of the workflow");

    Site { function, block: 0, step: u32::try_from(step).expect("fewer than 2^32 steps"), part: 0 }
}
