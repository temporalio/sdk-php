use super::Facts;
use super::zone::{Zone, steps};
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::graph::{Instruction, Key, Link, Meaning, Site};
use twa_ir::values::{Cell, OUTSIDE, Owner};

pub(super) struct Held<'a> {
    references: BTreeMap<Site, &'a BTreeSet<Cell>>,
    read: BTreeSet<&'a Cell>,
    grown: BTreeSet<&'a Cell>,
}

impl<'a> Held<'a> {
    pub fn new(facts: &'a Facts<'_>, zone: &Zone) -> Self {
        let read = zone.readers.iter().flat_map(|context| facts.touches.of(*context)).flat_map(|touch| &touch.read).collect();
        let mut held = Self { references: BTreeMap::new(), read, grown: BTreeSet::new() };
        let mut grown = vec![];
        for context in zone.contexts() {
            for (step, site) in steps(facts.bound.routine(context)) {
                let Some(touch) = facts.touches.at(context, site) else { continue };
                match &step.instruction {
                    Instruction::Refer(_) => {
                        held.references.insert(site, &touch.read);
                    }
                    Instruction::Load(_, row) if row.meaning == Meaning::Change => grown.extend(facts.grown(context, site, &touch.read)),
                    Instruction::Store(place, _) if place.links.iter().any(|link| matches!(link, Link::Append)) => {
                        grown.extend(touch.written.iter().flat_map(|reached| facts.grown(context, site, &reached.cells)));
                    }
                    _ => {}
                }
            }
        }
        held.grown = held.behind(grown);

        held
    }

    pub fn behind(&self, cells: impl IntoIterator<Item = &'a Cell>) -> BTreeSet<&'a Cell> {
        let mut behind = BTreeSet::new();
        let mut followed = BTreeSet::new();
        let mut pending: Vec<_> = cells.into_iter().collect();
        while let Some(cell) = pending.pop() {
            let reference = match &cell.owner {
                Owner::Object(site) if cell.key == Some(Key::Content) => self.references.get(site).map(|cells| (*site, *cells)),
                _ => None,
            };
            match reference {
                Some((site, cells)) if followed.insert(site) => pending.extend(cells),
                Some(_) => {}
                None => {
                    behind.insert(cell);
                }
            }
        }

        behind
    }

    pub fn is_read(&self, cell: &Cell) -> bool {
        cell.key.is_none() || is_content_of_a_reference(cell) || self.read.iter().any(|read| read.can_be(cell))
    }

    pub fn is_grown(&self, cell: &Cell) -> bool {
        self.grown.contains(cell)
    }
}

pub(super) fn is_content_of_a_reference(cell: &Cell) -> bool {
    let is_global = matches!(&cell.owner, Owner::Object(site) if site.function == OUTSIDE.function);

    cell.key == Some(Key::Content) && !is_global
}
