use std::collections::BTreeSet;
use twa_ir::graph::{Instruction, Key, Nothing, Operand, Row, Step};
use twa_ir::value::{Links, Origin, Source};
use twa_ir::values::{Observer, Spot, View};
use twa_php::language::Operator;

const OPERATORS: [Operator; 10] = [
    Operator::Add,
    Operator::Subtract,
    Operator::Multiply,
    Operator::Divide,
    Operator::Modulo,
    Operator::Plus,
    Operator::Negate,
    Operator::Increment,
    Operator::Decrement,
    Operator::ToInt,
];
const FUNCTIONS: [(&str, usize); 10] = [
    ("array_first", 0),
    ("array_key_exists", 1),
    ("array_keys", 0),
    ("array_shift", 0),
    ("array_slice", 0),
    ("array_unique", 0),
    ("array_values", 0),
    ("count", 0),
    ("in_array", 1),
    ("substr", 0),
];

#[derive(Debug, Default)]
pub struct Turned {
    origins: BTreeSet<Origin>,
}

impl Turned {
    pub fn paths(&self, source: &Source, links: &Links) -> BTreeSet<Vec<Key>> {
        let before = self.origins.iter().flat_map(|origin| links.all_before(origin));

        before.filter(|before| before.source == *source).map(|before| before.path).collect()
    }
}

fn turned<'a>(row: &Row, operands: &'a [Operand]) -> &'a [Operand] {
    match Operator::of(row) {
        Some(operator) if OPERATORS.contains(&operator) => operands,
        Some(_) => &[],
        None => FUNCTIONS.iter().find(|(name, _)| *name == &*row.name).and_then(|(_, position)| operands.get(*position..=*position)).unwrap_or_default(),
    }
}

impl Observer for Turned {
    fn step(&mut self, _: Spot, step: &Step<Nothing>, view: &dyn View) {
        let Instruction::Compute(row, operands) = &step.instruction else { return };
        for operand in turned(row, operands) {
            self.origins.extend(view.value(operand).origins.iter().cloned());
        }
    }
}
