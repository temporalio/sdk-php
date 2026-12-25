use super::last::method;
use super::own;
use crate::table::Table;
use std::collections::BTreeSet;
use twa_ir::graph::{Base, Constant, Instruction, Link, Nothing, Operand, Place, Reach, Slot, Step};
use twa_ir::values::{Bound, BoundRoutine, CallSite};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Written {
    Nothing,
    Slot(Slot),
    Field(String),
    Heap,
    All,
    ByOthers,
}

#[derive(Default)]
pub(super) struct Others {
    fields: BTreeSet<String>,
    heap: bool,
}

impl Written {
    pub fn by(step: &Step<Nothing>, table: &dyn Table) -> Self {
        match &step.instruction {
            Instruction::Store(place, _) | Instruction::Unset(place) | Instruction::Bind(place, _) => Self::place(place),
            Instruction::Unknown { reach: Reach::Frame | Reach::Places(..), .. } => Self::All,
            Instruction::Unknown { reach: Reach::Values(values), .. } => Self::given(values),
            Instruction::Call(..) => Self::Heap,
            Instruction::Compute(row, operands) => match method(step) {
                Some(method) if !method.form.is_operation() => Self::Nothing,
                Some(_) => Self::ByOthers,
                None if own::is_own(row) || table.text(row).is_some() => Self::Nothing,
                None => Self::given(operands),
            },
            _ => Self::Nothing,
        }
    }

    fn given(operands: &[Operand]) -> Self {
        if operands.iter().all(|operand| matches!(operand, Operand::Constant(_))) { Self::Nothing } else { Self::Heap }
    }

    fn place(place: &Place<Nothing>) -> Self {
        let field = place.links.iter().rev().find_map(|link| if let Link::Field(name) = link { Some(name) } else { None });
        match (field, &place.base) {
            (Some(Operand::Constant(name @ Constant::Text(_))), _) => Self::Field(name.to_string()),
            (Some(_), _) => Self::Heap,
            (None, Base::Slot(slot)) => Self::Slot(*slot),
            (None, _) => Self::Nothing,
        }
    }
}

impl Others {
    pub fn new(bound: &Bound, table: &dyn Table) -> Self {
        let mut others = Self::default();
        for own in bound.routines() {
            for written in written(own, table) {
                match written {
                    Written::Field(name) => others.fields.extend([name]),
                    Written::Heap | Written::All => others.heap = true,
                    Written::Nothing | Written::Slot(_) | Written::ByOthers => {}
                }
            }
        }

        others
    }

    pub fn write(&self, fields: &BTreeSet<String>) -> bool {
        self.heap && !fields.is_empty() || !self.fields.is_disjoint(fields)
    }
}

fn written(own: &BoundRoutine, table: &dyn Table) -> impl Iterator<Item = Written> {
    let steps = own.routine.blocks.iter().enumerate().flat_map(|(block, part)| (0..).zip(&part.steps).map(move |(step, own)| (CallSite { block, step }, own)));

    steps.filter(|(site, _)| !own.calls.contains_key(site)).map(|(_, step)| Written::by(step, table))
}
