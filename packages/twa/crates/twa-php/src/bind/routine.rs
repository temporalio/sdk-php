use crate::language::Operator;
use crate::late::{Block, Instruction, Late, Routine, Step};
use twa_ir::graph::{BlockId, End, Operand, Parameter, Reach, Register};

#[derive(Default)]
pub(super) struct Draft {
    blocks: Vec<Block>,
    registers: Register,
}

impl Draft {
    pub fn block(&mut self) -> BlockId {
        self.blocks.push(Block { steps: vec![], end: End::Return(Operand::NULL), line: 0, handler: None, error: None, abandon: None });

        self.blocks.len() - 1
    }

    pub fn emit(&mut self, block: BlockId, instruction: Instruction) -> Operand {
        let into = self.registers;
        self.registers += 1;
        self.blocks[block].steps.push(Step { into: Some(into), instruction, line: 0 });

        Operand::Register(into)
    }

    pub fn run(&mut self, block: BlockId, instruction: Instruction) {
        self.blocks[block].steps.push(Step { into: None, instruction, line: 0 });
    }

    pub fn compute(&mut self, block: BlockId, operator: Operator, operands: Vec<Operand>) -> Operand {
        self.emit(block, Instruction::Compute(operator.row(), operands))
    }

    pub fn unknown(&mut self, block: BlockId, reason: &str, reach: Reach<Late>) -> Operand {
        self.emit(block, Instruction::Unknown { kind: "Foreach".into(), reason: reason.into(), reach })
    }

    pub fn end(&mut self, block: BlockId, end: End) {
        self.blocks[block].end = end;
    }

    pub fn routine(self, name: &str, slots: &[&str], parameters: Vec<Parameter>) -> Routine {
        Routine {
            name: name.into(),
            slots: slots.iter().map(|name| (*name).into()).collect(),
            receiver: None,
            captures: vec![],
            parameters,
            is_coroutine: false,
            registers: self.registers,
            blocks: self.blocks,
        }
    }
}
