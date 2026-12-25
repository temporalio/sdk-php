mod constant;
mod filled;
mod owner;
mod question;
mod uses;

use super::Facts;
use question::Question;
use std::collections::BTreeSet;
use twa_ir::graph::{Constant, FunctionId, Name};
use twa_ir::questions::touched;
use twa_php::bind::Global;
use twa_php::index::Change;
use twa_php::index::value::Value;
use uses::Uses;

#[derive(Default)]
pub(super) struct Kept(BTreeSet<Name>);

impl Kept {
    pub fn has(&self, name: &str) -> bool {
        self.0.contains(name)
    }

    pub fn of(facts: &Facts<'_>) -> Self {
        let changed = touched(&facts.bound).into_iter().filter(|touched| touched.is_changed);
        let names: BTreeSet<_> = changed.map(|touched| touched.name).collect();

        Self(names.into_iter().filter(|name| facts.keeps_a_constant(name)).collect())
    }
}

impl Facts<'_> {
    fn keeps_a_constant(&self, name: &Name) -> bool {
        self.uses(name).is_some_and(|uses| !uses.is_asked_at_an_end && self.influence(&Question { name, uses, entries: self.entries() }).is_empty())
    }

    fn uses(&self, name: &Name) -> Option<Uses> {
        let index = self.bind.index;
        match Global::of(name)? {
            Global::Variable { function, name: variable, .. } => {
                (!index.changes_a_part(self.bind.source(function), &variable)).then(|| Uses::of(self, name, None)).flatten()
            }
            Global::Field { class, name: field } => {
                let start = self.start(&class, &field)?;

                self.reaches_each_writer(&class, &field).then(|| Uses::of(self, name, Some(start))).flatten()
            }
            _ => None,
        }
    }

    fn start(&self, class: &str, field: &str) -> Option<Constant> {
        let class = self.bind.index.class(class).ok()?;
        let property = class.properties.get(field)?;
        let Some(default) = property.default else { return Some(if property.hint.is_some() { Constant::Absent } else { Constant::Null }) };

        match self.bind.index.typed_value(default, property.hint.as_ref(), &property.scope) {
            Value::Constant(constant) => Some(constant),
            _ => None,
        }
    }

    fn reaches_each_writer(&self, class: &str, field: &str) -> bool {
        let reached: BTreeSet<FunctionId> = self.bound.routines().map(|own| self.bind.source(own.key.function)).collect();
        let index = self.bind.index;

        index.class(class).is_ok_and(|class| index.writers(&class, field).all(|writer| writer.change != Change::Part && reached.contains(&writer.routine)))
    }
}
