use super::inputs::{Inputs, unknown_inputs};
use super::language::Language;
use super::machine::Machine;
use super::table::{Fact, Values};
use crate::engine::{ContextId, Work};
use crate::graph::{FunctionId, Parameter, Passing, Site};
use crate::hash::Set;
use crate::value::{Atom, Content, Origins, Shape, Value};

#[derive(Default)]
pub(super) struct Started {
    pub(super) targets: Vec<ContextId>,
    pub(super) defaults: Vec<ContextId>,
}

struct Escape<'l, L> {
    language: &'l L,
    pending: Vec<Atom>,
    seen: Set<Atom>,
    started: Started,
    keeps_objects: bool,
}

impl<'l, L: Language> Escape<'l, L> {
    fn new(language: &'l L, keeps_objects: bool) -> Self {
        Self { language, pending: vec![], seen: Set::default(), started: Started::default(), keeps_objects }
    }

    fn add(&mut self, value: &Value) {
        for item in value.content.array().into_iter().flat_map(Shape::values) {
            self.add(item);
        }
        let named = self.language.named(&value.content).into_iter().map(Atom::Function);
        let own = value.content.atoms().iter().rev().filter(|atom| !atom.is_constant()).cloned();
        for atom in named.chain(own) {
            if self.seen.insert(atom.clone()) {
                self.pending.push(atom);
            }
        }
    }
}

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn escape(&mut self, values: impl IntoIterator<Item = Value>) {
        let started = self.values.escape(values.into_iter().collect(), false, self.work);
        self.values.record.outside.entry((self.context, self.site)).or_default().extend(started.targets.into_iter().chain(started.defaults));
    }

    pub(super) fn start_callables(&mut self, values: Vec<Value>) -> Started {
        let started = self.values.escape(values, true, self.work);
        self.record_calls(&started);

        started
    }

    pub(super) fn start_called(&mut self, callback: &Value) {
        let started = self.values.start(callback.content.atoms(), self.work);
        self.record_calls(&started);
    }

    fn record_calls(&mut self, started: &Started) {
        let place = (self.context, self.site);
        self.values.record.calls.entry(place).or_default().extend(started.targets.iter().copied());
        self.values.record.defaults.entry(place).or_default().extend(started.defaults.iter().copied());
    }
}

impl<L: Language> Values<'_, L> {
    pub(super) fn escape(&mut self, values: Vec<Value>, keeps_objects: bool, work: &mut Work<Fact>) -> Started {
        let mut escape = Escape::new(self.language, keeps_objects);
        values.iter().for_each(|value| escape.add(value));
        while let Some(atom) = escape.pending.pop() {
            self.escape_atom(&atom, &mut escape, work);
        }

        escape.started
    }

    fn start(&mut self, callables: &[Atom], work: &mut Work<Fact>) -> Started {
        let mut escape = Escape::new(self.language, true);
        for callable in callables {
            if let Atom::Function(function) | Atom::Closure(_, function) | Atom::Method(_, function) = callable {
                self.start_outside(*function, callable, &mut escape, work);
            }
        }

        escape.started
    }

    pub(super) fn escape_lost(&mut self, work: &mut Work<Fact>) {
        let mut seen: Set<Atom> = Set::default();
        while !self.lost.is_empty() {
            let mut atoms = std::mem::take(&mut self.lost);
            atoms.retain(|atom| seen.insert(atom.clone()));
            self.released.extend(atoms.iter().cloned());
            let values = vec![Value::new(Content::atoms_of(atoms))];
            let started = self.escape(values, false, work);
            self.started_by_lost.entry(self.current).or_default().extend(started.targets.into_iter().chain(started.defaults));
        }
    }

    fn escape_atom(&mut self, atom: &Atom, escape: &mut Escape<'_, L>, work: &mut Work<Fact>) {
        match atom {
            Atom::Constant(_) => {}
            Atom::Object(_, class) if self.language.is_stub(class) => {}
            Atom::Function(function) => self.start_outside(*function, atom, escape, work),
            Atom::Closure(site, function) | Atom::Method(site, function) => {
                work.read(Fact::Object(*site));
                self.heap.objects.get(site).into_iter().flat_map(|object| object.fields.values()).for_each(|value| escape.add(value));
                self.start_outside(*function, atom, escape, work);
            }
            Atom::Object(site, class) => {
                self.escape_site(*site, escape, work);
                if !escape.keeps_objects {
                    for method in self.language.methods(class) {
                        self.start_outside(method, atom, escape, work);
                    }
                }
                if let Some(later) = self.heap.later.get(site) {
                    escape.add(&later.value);
                }
            }
            Atom::Cell(site) => {
                self.escape_site(*site, escape, work);
                if !escape.keeps_objects && self.heap.add_wild_cells(Origins::default()) {
                    work.wake(&Fact::Outside);
                }
            }
            Atom::Coroutine(site) => {
                work.read(Fact::Coroutine(*site));
                for context in self.heap.coroutines.get(site).cloned().unwrap_or_default() {
                    escape.started.targets.push(context);
                    self.mark_outside(context, work);
                }
            }
        }
    }

    fn escape_site(&mut self, site: Site, escape: &mut Escape<'_, L>, work: &mut Work<Fact>) {
        work.read(Fact::Object(site));
        let object = self.heap.objects.entry(site).or_default();
        object.fields.values().chain(&object.rest).for_each(|value| escape.add(value));
        let is_single = object.class.as_ref().is_some_and(|class| self.language.is_single(class));
        if !escape.keeps_objects && !is_single && !std::mem::replace(&mut object.is_escaped, true) {
            work.wake(&Fact::Object(site));
            work.wake(&Fact::Reached(site));
        }
    }

    fn start_outside(&mut self, function: FunctionId, target: &Atom, escape: &mut Escape<'_, L>, work: &mut Work<Fact>) {
        let apart = if escape.keeps_objects { self.apart(function) } else { None };
        if let Some(contexts) = self.entered.get(&(function, target.clone(), apart)) {
            escape.started.targets.extend(contexts);

            return;
        }
        let flow = self.flow_of(function);
        let mut inputs = unknown_inputs(&flow, target, &self.heap, work);
        for (position, (argument, parameter)) in inputs.arguments.iter_mut().zip(&flow.routine.parameters).enumerate() {
            if parameter.passing == Passing::Cell {
                work.read(Fact::Outside);
                argument.join(&Value { origins: argument.origins.clone(), ..Value::new(self.heap.wild.content.clone()) }, &mut self.lost);
            } else if !parameter.is_variadic {
                argument.content = self.language.parameter(function, position);
            }
            if let Some(default) = parameter.default {
                self.join_default(argument, default, escape, work);
            }
        }
        let contexts = self.enter(&flow, inputs, apart, work);
        for context in &contexts {
            escape.started.targets.push(*context);
            self.mark_outside(*context, work);
        }
        let is_plain = |parameter: &Parameter| parameter.passing == Passing::Value && parameter.default.is_none();
        if matches!(target, Atom::Object(..)) && flow.routine.parameters.iter().all(is_plain) {
            self.entered.insert((function, target.clone(), apart), contexts);
        }
    }

    fn join_default(&mut self, argument: &mut Value, default: FunctionId, escape: &mut Escape<'_, L>, work: &mut Work<Fact>) {
        let flow = self.flow_of(default);
        for context in self.enter(&flow, Inputs::default(), None, work) {
            work.read(Fact::Returned(context));
            if let Some(returned) = self.contexts.get(context).returned.clone() {
                argument.join(&returned, &mut self.lost);
            }
            escape.started.defaults.push(context);
            self.mark_outside(context, work);
        }
    }

    pub(super) fn mark_outside(&mut self, id: ContextId, work: &mut Work<Fact>) {
        let context = self.contexts.get_mut(id);
        if std::mem::replace(&mut context.is_outside, true) {
            return;
        }
        let writes = context.writes.clone();
        self.add_outside_writes(&writes, work);
        work.wake(&Fact::Exposed(id));
    }
}
