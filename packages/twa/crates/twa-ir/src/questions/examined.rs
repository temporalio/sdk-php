use crate::graph::{Base, End, Instruction, Key, Meaning, Nothing, Operand, Place, Row, Step};
use crate::value::{Links, Origin, Origins, Source};
use crate::values::{Observer, Spot, View};
use std::collections::BTreeSet;

#[derive(Debug, Default)]
pub struct Examined {
    origins: BTreeSet<Origin>,
}

impl Examined {
    pub fn below(&self, source: &Source, links: &Links) -> BTreeSet<(Vec<Key>, Option<Key>)> {
        let before = self.origins.iter().flat_map(|origin| links.all_before(origin)).filter(|before| before.source == *source);

        before.flat_map(|before| below(&before)).collect()
    }

    fn add(&mut self, origins: &Origins) {
        self.origins.extend(origins.iter().cloned());
    }

    fn place(&mut self, place: &Place<Nothing>, row: &Row, view: &dyn View) {
        let mut value = match &place.base {
            Base::Slot(slot) => view.value(&Operand::Slot(*slot)),
            Base::Value(value) => view.value(value),
            Base::Global(_) => return,
            Base::Late(late) => match *late {},
        };
        for link in &place.links {
            self.add(&value.origins);
            value = view.part(&value, link);
        }
        if row.meaning == Meaning::Other {
            self.add(&value.origins);
        }
    }
}

fn only_keeps(row: &Row) -> bool {
    matches!(row.meaning, Meaning::List | Meaning::Map) || row.meaning == Meaning::Copy && !row.can_throw
}

fn below(origin: &Origin) -> impl Iterator<Item = (Vec<Key>, Option<Key>)> + use<> {
    let path = origin.path.clone();
    let lengths = 0..path.len() + usize::from(origin.is_below);

    lengths.map(move |length| (path[..length].to_vec(), path.get(length).cloned()))
}

impl Observer for Examined {
    fn step(&mut self, _: Spot, step: &Step<Nothing>, view: &dyn View) {
        match &step.instruction {
            Instruction::Compute(row, operands) if !only_keeps(row) => operands.iter().for_each(|operand| self.add(&view.value(operand).origins)),
            Instruction::Load(place, row) => self.place(place, row, view),
            _ => {}
        }
    }

    fn end(&mut self, _: Spot, end: &End, view: &dyn View) {
        if let End::Branch { condition, .. } = end {
            self.add(&view.value(condition).origins);
        }
    }
}
