use super::cells::{cells, whole_slot};
use crate::graph::{Base, Block, BlockId, Instruction, LateForm, Operand, Reach, Register, Routine, Slot, Step};
use std::collections::BTreeSet;

#[derive(Debug)]
pub struct Live {
    registers: usize,
    width: usize,
    cells: BTreeSet<Slot>,
    words: Vec<u64>,
}

struct Set<'a> {
    registers: usize,
    slots: usize,
    cells: &'a BTreeSet<Slot>,
    words: &'a mut [u64],
}

impl Live {
    pub fn new<Late: LateForm>(routine: &Routine<Late>, order: &[BlockId]) -> Self {
        let width = (routine.registers + routine.slots.len()).div_ceil(64).max(1);
        let mut live = Self { registers: routine.registers, width, cells: cells(routine), words: vec![0; width * routine.blocks.len()] };
        let mut words = vec![0; width];
        let mut has_changed = true;
        while has_changed {
            has_changed = false;
            for &block in order.iter().rev() {
                words.fill(0);
                live.block(routine, &routine.blocks[block], &mut words);
                let own = &mut live.words[block * width..(block + 1) * width];
                if *own != *words {
                    own.copy_from_slice(&words);
                    has_changed = true;
                }
            }
        }

        live
    }

    pub fn is_cell(&self, slot: Slot) -> bool {
        self.cells.contains(&slot)
    }

    pub fn has_register(&self, block: BlockId, register: Register) -> bool {
        register < self.registers && self.has(block, register)
    }

    pub fn has_slot(&self, block: BlockId, slot: Slot) -> bool {
        self.has(block, self.registers + slot)
    }

    fn has(&self, block: BlockId, bit: usize) -> bool {
        self.words[block * self.width + bit / 64] >> (bit % 64) & 1 == 1
    }

    fn add(&self, block: BlockId, words: &mut [u64]) {
        for (index, word) in words.iter_mut().enumerate() {
            *word |= self.words[block * self.width + index];
        }
    }

    fn add_handler(&self, handler: BlockId, error: Option<Register>, words: &mut [u64]) {
        let Some(error) = error else { return self.add(handler, words) };
        let (word, bit) = (error / 64, 1 << (error % 64));
        let was_live = words[word] & bit;
        self.add(handler, words);
        words[word] = words[word] & !bit | was_live;
    }

    fn block<Late: LateForm>(&self, routine: &Routine<Late>, block: &Block<Late>, words: &mut [u64]) {
        for next in block.end.successors() {
            self.add(next, words);
        }
        let mut set = Set { registers: routine.registers, slots: routine.slots.len(), cells: &self.cells, words };
        block.end.written().into_iter().for_each(|register| set.remove(register));
        block.end.operands().into_iter().for_each(|operand| set.read(operand));
        for step in block.steps.iter().rev() {
            set.step(step);
        }
        if let Some(next) = block.abandon {
            self.add(next, words);
        }
        if let Some(handler) = block.handler {
            self.add_handler(handler, routine.blocks[handler].error, words);
        }
    }
}

impl Set<'_> {
    fn insert(&mut self, bit: usize) {
        self.words[bit / 64] |= 1 << (bit % 64);
    }

    fn remove(&mut self, bit: usize) {
        self.words[bit / 64] &= !(1 << (bit % 64));
    }

    fn read(&mut self, operand: &Operand) {
        match operand {
            Operand::Register(register) => self.insert(*register),
            Operand::Slot(slot) => self.insert(self.registers + slot),
            Operand::Constant(_) | Operand::Function(_) => {}
        }
    }

    fn step<Late: LateForm>(&mut self, step: &Step<Late>) {
        step.into.into_iter().for_each(|register| self.remove(register));
        let written = match &step.instruction {
            Instruction::Store(place, _) => whole_slot(place).filter(|slot| !self.cells.contains(slot)),
            Instruction::Unset(place) | Instruction::Bind(place, _) => whole_slot(place),
            _ => None,
        };
        let places = step.instruction.places();
        let reads_all = match &step.instruction {
            Instruction::Late(_) | Instruction::Unknown { reach: Reach::Frame, .. } => true,
            _ => places.iter().any(|place| matches!(place.base, Base::Late(_))),
        };
        if reads_all {
            (0..self.slots).for_each(|slot| self.insert(self.registers + slot));
        }
        for place in places {
            match place.base {
                Base::Slot(slot) if written == Some(slot) => self.remove(self.registers + slot),
                Base::Slot(slot) => self.insert(self.registers + slot),
                Base::Global(_) | Base::Value(_) | Base::Late(_) => {}
            }
        }
        step.instruction.operands().into_iter().for_each(|operand| self.read(operand));
    }
}
