use crate::php;
use std::rc::Rc;
use twa_ir::effect::Effect;
use twa_ir::graph::{
    Block, BlockId, Creation, End, FunctionId, Instruction, Link, Nothing, Operand, Parameter, Passing, Place, Register, Routine, Row, Slot, Step,
};
use twa_ir::value::{Classes, Content};
use twa_ir::values::{Engine, Entry, Facts, Language, Resolution};
use twa_model::sdk;

pub struct Body {
    pub routine: Routine<Nothing>,
    current: BlockId,
}

pub struct Program {
    routines: Vec<Rc<Routine<Nothing>>>,
    effect: fn(&Row) -> Effect,
}

pub fn text(text: &str) -> Operand {
    Operand::text(text)
}

pub fn field(slot: Slot, name: &str) -> Place<Nothing> {
    Place::slot(slot).with(Link::Field(text(name)))
}

pub fn parameter(slot: Slot, passing: Passing) -> Parameter {
    Parameter { slot, passing, is_variadic: false, default: None }
}

pub fn named(name: &str) -> Rc<Row> {
    sdk::row(name).unwrap_or_else(|| php::row(name))
}

impl Body {
    pub fn new(name: &str, slots: &[&str]) -> Self {
        let routine = Routine {
            name: name.into(),
            slots: slots.iter().map(|slot| (*slot).into()).collect(),
            receiver: slots.iter().position(|slot| *slot == "this"),
            captures: vec![],
            parameters: vec![],
            is_coroutine: false,
            registers: 0,
            blocks: vec![],
        };
        let mut body = Self { routine, current: 0 };
        body.block();

        body
    }

    pub fn block(&mut self) -> BlockId {
        self.routine.blocks.push(Block { steps: vec![], end: End::Return(Operand::ABSENT), line: 0, handler: None, error: None, abandon: None });

        self.routine.blocks.len() - 1
    }

    pub fn handler(&mut self, block: BlockId) -> Operand {
        let error = self.register();
        self.routine.blocks[block].error = Some(error);

        Operand::Register(error)
    }

    pub fn handled_block(&mut self, handler: BlockId) -> BlockId {
        let block = self.block();
        self.routine.blocks[block].handler = Some(handler);

        block
    }

    pub fn start(&mut self, block: BlockId) {
        self.current = block;
    }

    fn register(&mut self) -> Register {
        self.routine.registers += 1;

        self.routine.registers - 1
    }

    pub fn emit(&mut self, instruction: Instruction<Nothing>) -> Operand {
        let into = self.register();
        self.routine.blocks[self.current].steps.push(Step { into: Some(into), instruction, line: 0 });

        Operand::Register(into)
    }

    pub fn load(&mut self, place: Place<Nothing>) -> Operand {
        self.emit(Instruction::Load(place, php::row("value")))
    }

    pub fn store(&mut self, place: Place<Nothing>, value: Operand) {
        self.emit(Instruction::Store(place, value));
    }

    pub fn compute(&mut self, row: &str, operands: &[Operand]) -> Operand {
        self.emit(Instruction::Compute(named(row), operands.to_vec()))
    }

    pub fn closure(&mut self, function: u32, captures: &[Operand]) -> Operand {
        self.emit(Instruction::New(Creation::Closure { function: FunctionId(function), captures: captures.to_vec() }))
    }

    pub fn end(&mut self, end: End) {
        self.routine.blocks[self.current].end = end;
    }

    pub fn jump(&mut self, block: BlockId) {
        self.end(End::Jump(block));
    }

    pub fn branch(&mut self, condition: Operand, then: BlockId, otherwise: BlockId) {
        self.end(End::Branch { condition, then, otherwise });
    }

    pub fn suspend(&mut self, value: Operand, next: BlockId) -> Operand {
        let into = self.register();
        self.end(End::Suspend { value, key: None, delegates: false, into, next });

        Operand::Register(into)
    }

    pub fn iterate(&mut self, array: Operand, position: Slot) -> (Operand, BlockId, BlockId) {
        let items = self.compute("copy", &[array]);
        self.store(Place::slot(position), Operand::int(0));
        let (head, body, exit) = (self.block(), self.block(), self.block());
        self.jump(head);
        self.start(head);
        let next = self.compute("+", &[Operand::Slot(position), Operand::int(1)]);
        self.store(Place::slot(position), next.clone());
        let count = self.compute("size", std::slice::from_ref(&items));
        let test = self.compute("<=", &[next, count]);
        self.branch(test, body, exit);
        self.start(body);

        (items, head, exit)
    }
}

impl Program {
    pub fn new(routines: impl IntoIterator<Item = Routine<Nothing>>, effect: fn(&Row) -> Effect) -> Self {
        Self { routines: routines.into_iter().map(Rc::new).collect(), effect }
    }

    pub fn engine(&self, class: &str, functions: &[u32]) -> Engine<'_, Self> {
        let entry = |function: &u32| Entry {
            function: FunctionId(*function),
            receiver: self.routines[*function as usize].receiver.map(|_| Content::instance(class.into())),
            arguments: vec![Content::any(); self.routines[*function as usize].parameters.len()],
        };

        Engine::new(self, &functions.iter().map(entry).collect::<Vec<_>>())
    }
}

impl Classes for Program {
    fn is_a(&self, class: &str, parent: &str) -> bool {
        class == parent
    }
}

impl Language for Program {
    type Late = Nothing;

    fn routine(&self, function: FunctionId) -> Rc<Routine<Nothing>> {
        self.routines[function.0 as usize].clone()
    }

    fn resolve(&self, step: &Step<Nothing>, _: &Facts<'_>, _: Register) -> Resolution {
        Resolution::Steps(vec![step.clone()])
    }

    fn effect(&self, row: &Row, operands: &[Content]) -> Effect {
        sdk::method(&row.name).map_or_else(|| (self.effect)(row), |method| (method.effect)(operands))
    }

    fn field(&self, _: &str, _: &twa_ir::graph::Key) -> Content {
        Content::any()
    }
}
