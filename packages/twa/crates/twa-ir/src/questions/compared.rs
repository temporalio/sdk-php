use crate::graph::{Constant, Instruction, Meaning, Nothing, Operand, Row, Step};
use crate::value::{Content, Links, Origin, Origins, Source};
use crate::values::{Observer, Spot, View};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default)]
pub struct Compared {
    constants: BTreeMap<Origin, BTreeSet<Constant>>,
}

impl Compared {
    pub fn with(&self, source: &Source, links: &Links) -> BTreeMap<Origin, BTreeSet<Constant>> {
        let mut found = BTreeMap::<Origin, BTreeSet<Constant>>::new();
        for (origin, constants) in &self.constants {
            for before in links.all_before(origin).into_iter().filter(|before| before.source == *source) {
                found.entry(before).or_default().extend(constants.iter().cloned());
            }
        }

        found
    }

    fn add(&mut self, origins: &Origins, constants: &[Constant]) {
        for origin in origins.iter() {
            self.constants.entry(origin.clone()).or_default().extend(constants.iter().cloned());
        }
    }

    fn row(&mut self, row: &Row, operands: &[Operand], view: &dyn View) {
        let [first, second, ..] = operands else { return };
        let (first, second) = (view.value(first), view.value(second));
        let is_strict = row.meaning == Meaning::Less;
        match row.meaning {
            Meaning::Same | Meaning::NotSame | Meaning::Equal | Meaning::NotEqual => {
                self.add(&first.origins, &constants(&second.content));
                self.add(&second.origins, &constants(&first.content));
            }
            Meaning::Less | Meaning::LessOrEqual => {
                self.add(&first.origins, &border(&second.content, if is_strict { -1 } else { 1 }));
                self.add(&second.origins, &border(&first.content, if is_strict { 1 } else { -1 }));
            }
            Meaning::ElementOf => {
                let items = second.content.array().into_iter().flat_map(|shape| shape.values());
                self.add(&first.origins, &items.flat_map(|item| constants(&item.content)).collect::<Vec<_>>());
            }
            Meaning::Not
            | Meaning::Truth
            | Meaning::Copy
            | Meaning::Change
            | Meaning::List
            | Meaning::Map
            | Meaning::Item
            | Meaning::ItemAt
            | Meaning::Claim
            | Meaning::Other => {}
        }
    }
}

fn constants(content: &Content) -> Vec<Constant> {
    content.constants().filter(|constant| **constant != Constant::Absent).cloned().collect()
}

fn border(content: &Content, step: i64) -> Vec<Constant> {
    let near = |constant: &Constant| match constant {
        Constant::Int(number) => Some(Constant::Int(number.saturating_add(step))),
        _ => None,
    };
    let own = constants(content);

    own.iter().filter_map(near).chain(own.iter().cloned()).collect()
}

impl Observer for Compared {
    fn step(&mut self, _: Spot, step: &Step<Nothing>, view: &dyn View) {
        if let Instruction::Compute(row, operands) = &step.instruction {
            self.row(row, operands, view);
        }
    }
}
