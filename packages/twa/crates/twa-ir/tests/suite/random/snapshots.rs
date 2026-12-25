use super::value::{ABSENT, Real, Thing};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use twa_ir::engine::ContextId;
use twa_ir::graph::{BlockId, End, FunctionId, Key, Nothing, Register, Site, Step};
use twa_ir::value::{Classes, Content, Links, NameId, Origin, Source, Value};
use twa_ir::values::{Observer, Spot, State, View};

#[derive(Default)]
pub struct Snapshots {
    pub contexts: BTreeMap<ContextId, FunctionId>,
    states: HashMap<(ContextId, u32, u32), State>,
    marked: BTreeSet<Origin>,
    outside: BTreeSet<Site>,
    left_out: BTreeSet<FunctionId>,
}

#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub registers: HashMap<Register, Real>,
    pub slots: Vec<Real>,
}

#[derive(Debug)]
pub enum Wrong {
    Value(String),
    Origin(String),
}

struct Cover<'a> {
    things: &'a [Thing],
    classes: &'a dyn Classes,
    marked: &'a BTreeSet<Origin>,
    has_marks: bool,
    names: HashMap<NameId, Real>,
}

impl Snapshots {
    fn add(&mut self, spot: Spot, view: &dyn View) {
        let Site { block, step, .. } = spot.site;
        self.contexts.insert(spot.context, view.context().function);
        self.outside.extend(Some(spot.site).filter(|site| view.is_outside(*site)));
        self.states.insert((spot.context, block, step), view.state().clone());
    }

    pub fn is_outside(&self, site: Site) -> bool {
        self.outside.contains(&site)
    }

    pub fn is_left_out(&self, function: FunctionId) -> bool {
        self.left_out.contains(&function)
    }

    pub fn has_left_out(&self) -> bool {
        !self.left_out.is_empty()
    }

    pub fn set_left_out(&mut self, functions: &BTreeSet<FunctionId>) {
        self.left_out.clone_from(functions);
    }

    pub fn set_marked(&mut self, source: &Source, links: &Links) {
        let states = self.states.values();
        let values = states.flat_map(|state| state.registers().map(|(_, value)| value).chain(state.slots()).chain(state.known().map(|(.., value)| value)));
        let origins: BTreeSet<_> = values.flat_map(|value| value.origins.iter().cloned()).collect();
        self.marked = origins.into_iter().filter(|origin| links.all_before(origin).iter().any(|before| before.source == *source)).collect();
    }

    pub fn check(&self, context: ContextId, block: BlockId, step: usize, frame: &Frame, things: &[Thing], classes: &dyn Classes) -> Result<(), Wrong> {
        let short = |number: usize| u32::try_from(number).unwrap();
        let Some(state) = self.states.get(&(context, short(block), short(step))) else {
            return Err(Wrong::Value("the engine says that this step does not run".into()));
        };
        let mut cover = Cover { things, classes, marked: &self.marked, has_marks: self.left_out.is_empty(), names: HashMap::new() };
        for (register, value) in state.registers() {
            cover.value(&format!("%{register}"), value, frame.registers.get(&register).unwrap_or(&ABSENT))?;
        }
        for (slot, value) in state.slots().iter().enumerate() {
            let is_dead = (block, step) != (0, 0) && value.name.is_none() && ABSENT.is_in(&value.content, things, classes);
            if !is_dead {
                cover.value(&format!("v{slot}"), value, &frame.slots[slot])?;
            }
        }
        for _ in 0..3 {
            for (pointer, key, value) in state.known() {
                cover.known(pointer, key, value)?;
            }
        }
        for (name, content) in state.facts() {
            cover.fact(name, content)?;
        }

        Ok(())
    }
}

impl Cover<'_> {
    fn value(&mut self, place: &str, value: &Value, real: &Real) -> Result<(), Wrong> {
        if !real.is_inside(value, self.things, self.classes) {
            return Err(Wrong::Value(format!("{place} is {real:?}, and the engine says {:?}", value.content)));
        }
        if real.is_mark() && self.has_marks && !value.origins.iter().any(|origin| self.marked.contains(origin)) {
            return Err(Wrong::Origin(format!("{place} is the argument, and the engine says that it comes from {:?}", value.origins)));
        }
        match value.name.map(|name| self.names.entry(name).or_insert_with(|| real.clone())) {
            Some(other) if other != real => Err(Wrong::Value(format!("{place} is {real:?}, and a different place with the same name is {other:?}"))),
            _ => Ok(()),
        }
    }

    fn known(&mut self, pointer: NameId, key: &Key, value: &Value) -> Result<(), Wrong> {
        let real = match self.names.get(&pointer) {
            Some(Real::Object(id) | Real::Cell(id)) => self.things[*id].fields.get(key).cloned().unwrap_or(ABSENT),
            Some(Real::Constant(_) | Real::Array(..) | Real::Function(_) | Real::Closure(..) | Real::Method(..) | Real::Coroutine(_)) => ABSENT,
            None => return Ok(()),
        };

        self.value(&format!("known {pointer:?} {key:?}"), value, &real)
    }

    fn fact(&self, name: NameId, content: &Content) -> Result<(), Wrong> {
        match self.names.get(&name) {
            Some(real) if !real.is_in(content, self.things, self.classes) => {
                Err(Wrong::Value(format!("fact {name:?} is {real:?}, and the engine says {content:?}")))
            }
            _ => Ok(()),
        }
    }
}

impl Observer for Snapshots {
    fn step(&mut self, spot: Spot, _: &Step<Nothing>, view: &dyn View) {
        self.add(spot, view);
    }

    fn end(&mut self, spot: Spot, _: &End, view: &dyn View) {
        self.add(spot, view);
    }
}
