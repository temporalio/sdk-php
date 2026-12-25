use super::operators::{Mode, Operator};
use twa_ir::graph::{Argument, Block, BlockId, End, Instruction, LateForm, Link, Operand, Parameter, Passing, Place, Register, Routine, Slot, Step};

const CALLBACK: Slot = 0;
const ARRAY: Slot = 1;
const RESULT: Slot = 2;
const POSITION: Slot = 3;
const SLOTS: [&str; 4] = ["callback", "array", "result", "position"];
const TEST: BlockId = 1;
const BODY: BlockId = 2;
const KEEP: BlockId = 3;
const NEXT: BlockId = 4;
const DONE: BlockId = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loop {
    Map,
    FilterByItem,
    FilterByKey,
    FilterByBoth,
    FilterByTruth,
    Reduce,
}

struct Body<Late: LateForm> {
    blocks: Vec<Block<Late>>,
    registers: Register,
}

impl Loop {
    pub fn routine<Late: LateForm>(self) -> Routine<Late> {
        let mut body = Body { blocks: (0..=DONE).map(|_| block()).collect(), registers: 0 };
        let count = body.compute(0, Operator::Count, vec![Operand::Slot(ARRAY)]);
        body.store(0, Place::slot(POSITION), Operand::int(1));
        let first = match self {
            Self::Reduce => body.emit(0, Instruction::Load(Place::slot(RESULT), Mode::Value.row())),
            _ => body.compute(0, Operator::Array, vec![]),
        };
        body.store(0, Place::slot(RESULT), first);
        body.end(0, End::Jump(TEST));
        let has_more = body.compute(TEST, Operator::LessOrEqual, vec![Operand::Slot(POSITION), count]);
        body.end(TEST, End::Branch { condition: has_more, then: BODY, otherwise: DONE });
        self.turn(&mut body);
        let next = body.compute(NEXT, Operator::Add, vec![Operand::Slot(POSITION), Operand::int(1)]);
        body.store(NEXT, Place::slot(POSITION), next);
        body.end(NEXT, End::Jump(TEST));
        body.end(DONE, End::Return(Operand::Slot(RESULT)));

        Routine {
            name: self.name().into(),
            slots: SLOTS.map(Into::into).to_vec(),
            receiver: None,
            captures: vec![],
            parameters: self.parameters().iter().map(|slot| parameter(*slot)).collect(),
            is_coroutine: false,
            registers: body.registers,
            blocks: body.blocks,
        }
    }

    fn turn<Late: LateForm>(self, body: &mut Body<Late>) {
        let item = body.compute(BODY, Operator::ItemAt, vec![Operand::Slot(ARRAY), Operand::Slot(POSITION)]);
        let key = body.compute(BODY, Operator::KeyAt, vec![Operand::Slot(ARRAY), Operand::Slot(POSITION)]);
        let given = match self {
            Self::Map | Self::FilterByItem => vec![item.clone()],
            Self::FilterByKey => vec![key.clone()],
            Self::FilterByBoth => vec![item.clone(), key.clone()],
            Self::Reduce => vec![Operand::Slot(RESULT), item.clone()],
            Self::FilterByTruth => vec![],
        };
        let answer = if self == Self::FilterByTruth { item.clone() } else { body.call(BODY, given) };
        let element = Place::slot(RESULT).with(Link::Index(key));
        match self {
            Self::Map => body.store(BODY, element, answer),
            Self::Reduce => body.store(BODY, Place::slot(RESULT), answer),
            _ => {
                let is_kept = body.compute(BODY, Operator::ToBool, vec![answer]);
                body.store(KEEP, element, item);
                body.end(KEEP, End::Jump(NEXT));
                body.end(BODY, End::Branch { condition: is_kept, then: KEEP, otherwise: NEXT });

                return;
            }
        }
        body.end(BODY, End::Jump(NEXT));
        body.end(KEEP, End::Jump(NEXT));
    }

    fn name(self) -> &'static str {
        match self {
            Self::Map => "array_map",
            Self::Reduce => "array_reduce",
            _ => "array_filter",
        }
    }

    fn parameters(self) -> &'static [Slot] {
        match self {
            Self::Map => &[CALLBACK, ARRAY],
            Self::Reduce => &[ARRAY, CALLBACK, RESULT],
            _ => &[ARRAY, CALLBACK],
        }
    }
}

fn parameter(slot: Slot) -> Parameter {
    Parameter { slot, passing: Passing::Value, is_variadic: false, default: None }
}

fn block<Late: LateForm>() -> Block<Late> {
    Block { steps: vec![], end: End::Return(Operand::NULL), line: 0, handler: None, error: None, abandon: None }
}

impl<Late: LateForm> Body<Late> {
    fn emit(&mut self, block: BlockId, instruction: Instruction<Late>) -> Operand {
        let into = self.registers;
        self.registers += 1;
        self.blocks[block].steps.push(Step { into: Some(into), instruction, line: 0 });

        Operand::Register(into)
    }

    fn compute(&mut self, block: BlockId, operator: Operator, operands: Vec<Operand>) -> Operand {
        self.emit(block, Instruction::Compute(operator.row(), operands))
    }

    fn call(&mut self, block: BlockId, given: Vec<Operand>) -> Operand {
        self.emit(block, Instruction::Call(Operand::Slot(CALLBACK), given.into_iter().map(Argument::Value).collect()))
    }

    fn store(&mut self, block: BlockId, place: Place<Late>, value: Operand) {
        self.blocks[block].steps.push(Step { into: None, instruction: Instruction::Store(place, value), line: 0 });
    }

    fn end(&mut self, block: BlockId, end: End) {
        self.blocks[block].end = end;
    }
}
