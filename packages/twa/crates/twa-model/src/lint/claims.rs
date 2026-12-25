use crate::questions::Asked;
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::engine::ContextId;
use twa_ir::graph::{Creation, FunctionId, Instruction, Line, Meaning, Name, Nothing, Operand, Site, Step};
use twa_ir::questions::Caller;
use twa_ir::value::{Links, Origins, Source};
use twa_ir::values::{Observer, Spot, View};
use twa_php::bind::text;

#[derive(Default)]
pub(super) struct Claims {
    given: BTreeMap<Site, Name>,
    callees: BTreeMap<(ContextId, FunctionId), Origins>,
    receivers: BTreeMap<(ContextId, Line), Origins>,
}

pub(super) struct Claimed<'a> {
    pub claims: Claims,
    pub asked: &'a Asked,
    pub links: &'a Links,
}

impl Claimed<'_> {
    pub fn of_finding(&self, way: &[Caller], construct: &str) -> Option<Name> {
        let last = way.last().filter(|_| construct.contains("::")).and_then(|last| self.claims.receivers.get(&(last.context, last.line)));

        self.of_way(way, &mut BTreeSet::new()).or_else(|| self.given(last?, &mut BTreeSet::new()))
    }

    fn of_way(&self, way: &[Caller], seen: &mut BTreeSet<ContextId>) -> Option<Name> {
        let callee = |pair: &[Caller]| (pair[0].context, self.asked.bound.routine(pair[1].context).key.function);

        way.windows(2).filter_map(|pair| self.claims.callees.get(&callee(pair))).find_map(|origins| self.given(origins, seen))
    }

    fn given(&self, origins: &Origins, seen: &mut BTreeSet<ContextId>) -> Option<Name> {
        self.links.all_before_each(origins).iter().find_map(|source| match source {
            Source::Step(site) => self.claims.given.get(site).cloned().or_else(|| self.of_contexts(self.contexts(site.function), seen)),
            Source::Returned(context) | Source::Raised(context) => self.of_contexts(vec![*context], seen),
            _ => None,
        })
    }

    fn contexts(&self, function: FunctionId) -> Vec<ContextId> {
        let all = (0..).map(ContextId).zip(self.asked.bound.routines());

        all.filter(|(_, own)| own.key.function == function).map(|(context, _)| context).collect()
    }

    fn of_contexts(&self, contexts: Vec<ContextId>, seen: &mut BTreeSet<ContextId>) -> Option<Name> {
        let mut claims = contexts.into_iter().filter_map(|context| {
            let mut way = self.asked.ways.to(context).filter(|_| seen.insert(context))?;
            way.push(Caller { context, line: 0, unknown: None });

            Some(self.of_way(&way, seen))
        });
        let first = claims.next()??;

        claims.all(|claim| claim.is_some()).then_some(first)
    }
}

impl Observer for Claims {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        let origins = |operand: &Operand| view.value(operand).origins;
        match &step.instruction {
            Instruction::Compute(row, operands) if row.meaning == Meaning::Claim => {
                self.given.extend(text(&view.value(&operands[2]).content).map(|claim| (spot.site, claim)));
            }
            Instruction::Compute(row, operands) if row.name.contains("::") => {
                self.receivers.entry((spot.context, spot.line)).or_default().join(&operands.first().map(origins).unwrap_or_default());
            }
            Instruction::New(Creation::Method { owner, targets }) => {
                for (_, function) in targets {
                    self.callees.entry((spot.context, *function)).or_default().join(&origins(owner));
                }
            }
            _ => {}
        }
    }
}
