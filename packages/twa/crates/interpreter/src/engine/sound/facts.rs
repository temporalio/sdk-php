use super::Counts;
use super::cover::{cells, print};
use crate::engine::bound::graph::Place;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use twa_ir::effect::Effect;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Creation, End, Instruction, Key, Nothing, Operand, Site, Step};
use twa_ir::value::Value;
use twa_ir::values::{Bound, ContextKey, Engine, Exits, Language, Observer, Spot, State, View};

pub struct Seen {
    pub state: State,
    pub looked: Vec<Value>,
}

#[derive(Default)]
pub struct Facts {
    pub seen: HashMap<Place, Seen>,
    pub steps: BTreeMap<Place, Vec<Step<Nothing>>>,
    pub effects: HashMap<(Place, usize), Effect>,
    pub raises: HashSet<Place>,
    pub exits: Vec<Exits>,
    pub escaped: HashSet<Site>,
    pub outside: HashSet<(Site, Option<Key>)>,
    pub counts: Counts,
    sites: BTreeSet<Site>,
}

impl Facts {
    pub fn of<L: Language>(engine: &mut Engine<'_, L>, bound: &Bound) -> Self {
        let mut facts = engine.ask(Self::default());
        for (position, routine) in bound.routines().enumerate() {
            let context = ContextId(position as u32);
            for site in &routine.raises {
                facts.raises.insert(facts.origin(context, site.block, site.step));
            }
            facts.exits.push(engine.exits(context));
        }
        facts.escaped = facts.sites.iter().filter(|site| engine.is_escaped(**site)).copied().collect();
        facts.outside = engine.outside_places().into_iter().collect();

        facts
    }

    pub fn origin(&self, context: ContextId, block: usize, position: usize) -> Place {
        let mut left = position;
        let mut next = 0;
        for (place, steps) in self.steps.range((context, block, 0)..=(context, block, usize::MAX)) {
            if left < steps.len() {
                return *place;
            }
            left -= steps.len();
            next = place.2 + 1;
        }

        (context, block, next)
    }

    fn add(&mut self, spot: Spot, view: &dyn View) -> Place {
        let place = (spot.context, spot.site.block as usize, spot.site.step as usize);
        if spot.site.part == 0 {
            let state = view.state().clone();
            let looked = (0..state.slots().len()).map(|slot| view.value(&Operand::Slot(slot))).collect();
            self.counts.add(spot.context, &state);
            self.sites.extend(state.slots().iter().flat_map(|value| cells(&value.content)));
            self.seen.insert(place, Seen { state, looked });
        }

        place
    }
}

impl Facts {
    pub fn text(&self, contexts: &[ContextKey]) -> String {
        let mut places: Vec<_> = self.seen.keys().copied().collect();
        places.sort_unstable();
        let mut lines = vec![];
        for place in places {
            let seen = &self.seen[&place];
            if (place.1, place.2) == (0, 0) {
                lines.push(format!("context {} {:?}", place.0.0, contexts[place.0.0 as usize]));
            }
            let is_raised = if self.raises.contains(&place) { " raises" } else { "" };
            lines.push(format!("  block {} step {}{is_raised}", place.1, place.2));
            for (register, value) in seen.state.registers() {
                lines.push(format!("      %{register} {:?} {}", value.name, print(&value.content)));
            }
            for (slot, value) in seen.state.slots().iter().enumerate() {
                lines.push(format!("      ${slot} {:?} {}", value.name, print(&value.content)));
            }
            for (name, key, value) in seen.state.known() {
                lines.push(format!("      {name:?}.{key:?} {:?} {}", value.name, print(&value.content)));
            }
            for step in self.steps.get(&place).into_iter().flatten() {
                lines.push(format!("    {step:?}"));
            }
        }

        lines.join("\n")
    }
}

impl Observer for Facts {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        let place = self.add(spot, view);
        let part = spot.site.part as usize;
        if let Instruction::Compute(row, operands) = &step.instruction {
            self.effects.insert((place, part), view.effect(row, operands));
        }
        if let Instruction::New(Creation::Object { .. }) | Instruction::Refer(_) = &step.instruction {
            self.sites.insert(spot.site);
        }
        let steps = self.steps.entry(place).or_default();
        steps.truncate(part);
        steps.push(step.clone());
    }

    fn end(&mut self, spot: Spot, _: &End, view: &dyn View) {
        self.add(spot, view);
    }
}
