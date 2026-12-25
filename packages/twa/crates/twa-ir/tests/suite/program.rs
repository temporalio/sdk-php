use crate::rows;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use twa_ir::effect::Effect;
use twa_ir::graph::{
    Argument, Block, BlockId, Constant, Creation, End, FunctionId, Instruction, Key, LateForm, Link, Name, Nothing, Operand, Parameter, Passing, Place,
    Register, Routine, Row, Slot, Step,
};
use twa_ir::questions::Compared;
use twa_ir::value::{Classes, Content, Origin, Source};
use twa_ir::values::{Engine, Entry, Facts, Gives, HiddenCall, Language, Observer, Resolution, Taken};

pub struct Body<Late: LateForm> {
    pub routine: Routine<Late>,
    current: BlockId,
}

pub struct Program<Late: LateForm = Nothing> {
    pub routines: BTreeMap<FunctionId, Rc<Routine<Late>>>,
    pub resolve: fn(&Step<Late>, &Facts<'_>, Register) -> Resolution,
    accepted: Content,
    pub methods: Vec<FunctionId>,
}

pub fn text(text: &str) -> Operand {
    Operand::text(text)
}

pub fn field<Late: LateForm>(slot: Slot, name: &str) -> Place<Late> {
    Place::slot(slot).with(Link::Field(text(name)))
}

impl<Late: LateForm> Body<Late> {
    pub fn new(name: &str, slots: &[&str], parameters: &[Slot]) -> Self {
        let parameter = |slot: &Slot| Parameter { slot: *slot, passing: Passing::Value, is_variadic: false, default: None };
        let routine = Routine {
            name: name.into(),
            slots: slots.iter().map(|slot| Name::from(*slot)).collect(),
            receiver: slots.iter().position(|slot| *slot == "this"),
            captures: vec![],
            parameters: parameters.iter().map(parameter).collect(),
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

    pub fn start(&mut self, block: BlockId) {
        self.current = block;
    }

    pub fn register(&mut self) -> Register {
        self.routine.registers += 1;

        self.routine.registers - 1
    }

    pub fn emit(&mut self, instruction: Instruction<Late>) -> Operand {
        let into = self.register();
        let line = u32::try_from(self.routine.registers).unwrap();
        self.routine.blocks[self.current].steps.push(Step { into: Some(into), instruction, line });

        Operand::Register(into)
    }

    pub fn load(&mut self, place: Place<Late>) -> Operand {
        self.emit(Instruction::Load(place, rows::value()))
    }

    pub fn store(&mut self, place: Place<Late>, value: Operand) -> Operand {
        self.emit(Instruction::Store(place, value))
    }

    pub fn compute(&mut self, row: Rc<Row>, operands: &[Operand]) -> Operand {
        self.emit(Instruction::Compute(row, operands.to_vec()))
    }

    pub fn call(&mut self, target: Operand, arguments: &[Operand]) -> Operand {
        self.emit(Instruction::Call(target, arguments.iter().cloned().map(Argument::Value).collect()))
    }

    pub fn method(&mut self, owner: Operand, class: &str, function: FunctionId, arguments: &[Operand]) -> Operand {
        let method = self.emit(Instruction::New(Creation::Method { owner, targets: vec![(class.into(), function)] }));

        self.call(method, arguments)
    }

    pub fn end(&mut self, end: End) {
        self.routine.blocks[self.current].end = end;
    }

    pub fn branch(&mut self, condition: Operand) -> (BlockId, BlockId) {
        let (then, otherwise) = (self.block(), self.block());
        self.end(End::Branch { condition, then, otherwise });

        (then, otherwise)
    }

    pub fn suspend(&mut self, value: Operand) -> Operand {
        let (into, next) = (self.register(), self.block());
        self.end(End::Suspend { value, key: None, delegates: false, into, next });
        self.start(next);

        Operand::Register(into)
    }

    pub fn give(&mut self, value: Operand) {
        self.end(End::Return(value));
    }
}

impl Program<Nothing> {
    pub fn new(bodies: Vec<Body<Nothing>>) -> Self {
        Self::with(bodies, |_, _, _| Resolution::NoFacts)
    }
}

impl<Late: LateForm> Program<Late> {
    pub fn with(bodies: Vec<Body<Late>>, resolve: fn(&Step<Late>, &Facts<'_>, Register) -> Resolution) -> Self {
        Self {
            routines: (0..).map(FunctionId).zip(bodies.into_iter().map(|body| Rc::new(body.routine))).collect(),
            resolve,
            accepted: Content::any_or_absent(),
            methods: vec![],
        }
    }

    pub fn accepting(self, accepted: Content) -> Self {
        Self { accepted, ..self }
    }

    pub fn with_methods(self, methods: Vec<FunctionId>) -> Self {
        Self { methods, ..self }
    }

    pub fn entry(&self) -> Entry {
        let routine = &self.routines[&FunctionId(0)];

        Entry {
            function: FunctionId(0),
            receiver: routine.receiver.map(|_| Content::instance("Flow".into())),
            arguments: vec![Content::any(); routine.parameters.len()],
            is_apart: false,
        }
    }

    pub fn compared(&self, source: &Source) -> BTreeMap<Origin, BTreeSet<Constant>> {
        let mut engine = Engine::new(self, &[self.entry()]);
        let found = engine.ask(Compared::default());

        found.with(source, engine.links())
    }

    pub fn ask<O: Observer>(&self, question: O) -> O {
        let mut engine = Engine::new(self, &[self.entry()]);
        assert!(engine.is_stable());

        engine.ask(question)
    }
}

impl<Late: LateForm> Classes for Program<Late> {
    fn is_a(&self, class: &str, parent: &str) -> bool {
        class == parent || parent == "Throwable" && class.ends_with("Error")
    }
}

impl<Late: LateForm> Language for Program<Late> {
    type Late = Late;

    fn routine(&self, function: FunctionId) -> Rc<Routine<Late>> {
        self.routines[&function].clone()
    }

    fn resolve(&self, step: &Step<Late>, facts: &Facts<'_>, free: Register) -> Resolution {
        (self.resolve)(step, facts, free)
    }

    fn effect(&self, row: &Row, operands: &[Content]) -> Effect {
        rows::effect(row, operands)
    }

    fn called(&self, row: &Row, _: &[Content]) -> Vec<usize> {
        if *row.name == *"sort" { vec![1] } else { vec![] }
    }

    fn hidden(&self, row: &Row, operands: &[Content]) -> Vec<HiddenCall> {
        let gives = match &*row.name {
            "counted" => Gives::Result,
            "written" => Gives::Operand,
            _ => return vec![],
        };
        if !operands[0].has_objects() {
            return vec![];
        }
        let targets = vec![("A".into(), FunctionId(1))];
        let arguments = vec![if operands.len() > 1 { Taken::Operand(1) } else { Taken::Unknown }];

        vec![HiddenCall { operand: 0, is_of_items: false, targets, arguments, gives, is_certain: true }]
    }

    fn gives_suspended(&self, row: &Row) -> bool {
        *row.name == *"current"
    }

    fn parameter(&self, _: FunctionId, _: usize) -> Content {
        self.accepted.clone()
    }

    fn methods(&self, class: &str) -> Vec<FunctionId> {
        if class == "A" { self.methods.clone() } else { vec![] }
    }

    fn is_typed(&self, _: &str, field: &Key) -> bool {
        *field == Key::text("typed")
    }

    fn is_filled(&self, _: &str, field: &Key) -> bool {
        *field == Key::text("filled")
    }

    fn global(&self, _: &Name) -> Content {
        Content::constant(Constant::Null)
    }
}
