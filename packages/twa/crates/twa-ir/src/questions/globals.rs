use crate::context::ContextId;
use crate::graph::{Base, Instruction, Line, Name};
use crate::values::Bound;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Touched {
    pub context: ContextId,
    pub line: Line,
    pub name: Name,
    pub is_changed: bool,
}

pub fn touched(bound: &Bound) -> BTreeSet<Touched> {
    let mut found = BTreeSet::new();
    for (context, own) in (0..).map(ContextId).zip(bound.routines()) {
        let reached = own.routine.blocks.iter().zip(&own.reached).filter(|(_, is_reached)| **is_reached);
        for step in reached.flat_map(|(block, _)| &block.steps) {
            let is_changed = !matches!(step.instruction, Instruction::Load(..));
            let names = step.instruction.places().into_iter().filter_map(|place| if let Base::Global(name) = &place.base { Some(name) } else { None });
            found.extend(names.map(|name| Touched { context, line: step.line, name: name.clone(), is_changed }));
        }
    }

    found
}
