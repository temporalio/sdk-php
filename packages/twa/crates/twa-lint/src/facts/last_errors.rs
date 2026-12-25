use super::Facts;
use std::collections::BTreeSet;
use twa_ir::effect::Read;
use twa_ir::engine::ContextId;
use twa_ir::graph::{BlockId, End, Instruction, Nothing, Step};
use twa_ir::questions::{At, Reading, Walk, walk};
use twa_php::language::{LAST_ERRORS, LastError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fact {
    Runs,
    OfOthers(usize),
}

struct Search<'a> {
    facts: &'a Facts<'a>,
    errors: Vec<&'static LastError>,
    found: BTreeSet<Reading>,
}

impl Facts<'_> {
    pub fn errors_of_others(&self) -> Vec<Reading> {
        let errors: Vec<_> = LAST_ERRORS.iter().filter(|error| self.has_reader(error)).collect();
        if errors.is_empty() {
            return vec![];
        }
        let mut search = Search { facts: self, errors, found: BTreeSet::new() };
        let starts = search.all();
        walk(&self.bound, &mut search, self.entries().into_iter().flat_map(|entry| starts.iter().map(move |fact| (entry, *fact))));

        search.found.into_iter().filter(|reading| self.is_replayed(reading)).collect()
    }

    fn has_reader(&self, error: &LastError) -> bool {
        let steps = self.bound.routines().flat_map(|own| &own.routine.blocks).flat_map(|block| &block.steps);

        steps.into_iter().any(|step| matches!(&step.instruction, Instruction::Compute(row, _) if error.is_read_by(&row.name)))
    }
}

impl Search<'_> {
    fn all(&self) -> Vec<Fact> {
        std::iter::once(Fact::Runs).chain((0..self.errors.len()).map(Fact::OfOthers)).collect()
    }
}

impl Walk for Search<'_> {
    type Fact = Fact;

    fn step(&mut self, at: At<'_>, step: &Step<Nothing>, fact: &Fact) -> Vec<Fact> {
        let Fact::OfOthers(error) = fact else { return vec![*fact] };
        let error = self.errors[*error];
        match &step.instruction {
            Instruction::Unknown { .. } => return vec![],
            Instruction::Compute(row, _) if error.is_read_by(&row.name) => {
                self.found.insert(Reading {
                    context: at.context,
                    function: at.own.key.function,
                    line: step.line,
                    row: row.name.clone(),
                    read: Read::SharedState,
                    is_certain: true,
                });
            }
            Instruction::Compute(row, _) => {
                let effect = at.site().and_then(|site| self.facts.touches.at(at.context, site)).and_then(|touch| touch.effect.as_ref());
                if effect.is_some_and(|effect| error.is_set_by(&row.name, effect)) {
                    return vec![];
                }
            }
            _ => {}
        }

        vec![*fact]
    }

    fn enter(&mut self, _: At<'_>, _: &Step<Nothing>, _: ContextId, fact: &Fact) -> Vec<Fact> {
        vec![*fact]
    }

    fn leave(&mut self, _: At<'_>, _: &Step<Nothing>, _: ContextId, fact: &Fact) -> Vec<Fact> {
        vec![*fact]
    }

    fn end(&mut self, at: At<'_>, end: &End, _: Option<BlockId>, fact: &Fact) -> Vec<Fact> {
        let is_wait = matches!(end, End::Suspend { .. }) && self.facts.touches.wait(at.context, at.place.block).is_none_or(|wait| !wait.is_of_routine);

        if is_wait && *fact == Fact::Runs { self.all() } else { vec![*fact] }
    }
}
