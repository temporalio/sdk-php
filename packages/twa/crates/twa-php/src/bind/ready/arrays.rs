use crate::index::fold::key;
use crate::index::value::Value;
use crate::language::Operator;
use crate::late::{Base, Instruction, Routine, Step};
use std::collections::HashSet;
use twa_ir::graph::{Constant, Key, Link, Operand, Register};

pub(super) struct Literal {
    pub array: Register,
    left: usize,
    next: i64,
    items: Vec<(Key, Operand)>,
}

pub(super) fn literals(routine: &Routine) -> HashSet<Register> {
    let steps = routine.blocks.iter().flat_map(|block| &block.steps);

    steps.filter(|step| is_empty_array(&step.instruction)).filter_map(|step| step.into).collect()
}

pub(super) fn with_unknown_keys(routine: &Routine) -> HashSet<Register> {
    let steps = routine.blocks.iter().flat_map(|block| &block.steps);
    let has_unknown_key = |(_, index, _): &(Register, Option<&Operand>, &Operand)| index.is_some_and(|index| !is_constant(index));

    steps.filter_map(|step| item(&step.instruction)).filter(has_unknown_key).map(|(array, ..)| array).collect()
}

pub(super) fn is_empty_array(instruction: &Instruction) -> bool {
    matches!(instruction, Instruction::Compute(row, operands) if Operator::of(row) == Some(Operator::Array) && operands.is_empty())
}

pub(super) fn item(instruction: &Instruction) -> Option<(Register, Option<&Operand>, &Operand)> {
    let Instruction::Store(place, value) = instruction else { return None };
    let Base::Value(Operand::Register(array)) = place.base else { return None };
    match &place.links[..] {
        [Link::Append] => Some((array, None, value)),
        [Link::Index(index)] => Some((array, Some(index), value)),
        _ => None,
    }
}

impl Literal {
    pub fn of(array: Register, later: &[Step]) -> Option<Self> {
        let own = |step: &Step| item(&step.instruction).filter(|item| item.0 == array).map(|item| item.1.is_none_or(is_constant));
        let is_use = |step: &&Step| own(step).is_some() || uses(step, array);
        let left = later.iter().filter(is_use).map_while(own).take_while(|is_known| *is_known).count();

        (left > 0).then_some(Self { array, left, next: 0, items: vec![] })
    }

    pub fn add(&mut self, index: Option<&Operand>, value: Operand) -> bool {
        self.left -= 1;
        let own = index.and_then(constant_key).unwrap_or(Key::Int(self.next));
        if let Key::Int(number) = own {
            self.next = self.next.max(number + 1);
        }
        match self.items.iter_mut().find(|(known, _)| *known == own) {
            Some(known) => known.1 = value,
            None => self.items.push((own, value)),
        }

        self.left == 0
    }

    pub fn instruction(&self) -> Instruction {
        let is_list = (0..).zip(&self.items).all(|(position, (key, _))| *key == Key::Int(position));
        if is_list {
            return Instruction::Compute(Operator::Array.row(), self.items.iter().map(|(_, value)| value.clone()).collect());
        }
        let pairs = self.items.iter().flat_map(|(key, value)| [operand(key), value.clone()]);

        Instruction::Compute(Operator::Map.row(), pairs.collect())
    }
}

fn constant_key(index: &Operand) -> Option<Key> {
    if let Operand::Constant(constant) = index { key(&Value::Constant(constant.clone())) } else { None }
}

fn is_constant(index: &Operand) -> bool {
    constant_key(index).is_some_and(|key| key != Key::Int(i64::MAX))
}

fn operand(key: &Key) -> Operand {
    match key {
        Key::Int(number) => Operand::int(*number),
        Key::Text(text) => Operand::Constant(Constant::Text(text.clone())),
        Key::Content => Operand::NULL,
    }
}

fn uses(step: &Step, register: Register) -> bool {
    step.into == Some(register) || step.instruction.operands().contains(&&Operand::Register(register))
}
