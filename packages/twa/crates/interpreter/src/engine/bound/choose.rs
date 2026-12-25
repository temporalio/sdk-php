use super::Result;
use super::graph::{Bond, Graph, function_of};
use crate::engine::Engine;
use crate::engine::frame::{Activation, Frame};
use crate::engine::object::{Function, Target};
use crate::value::Value;
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use twa_ir::engine::ContextId;
use twa_ir::graph::{FunctionId, Name};
use twa_ir::value::Atom;
use twa_ir::values::ContextKey;

pub const OUTSIDE: &str = "outside.php";

impl Engine<'_> {
    pub fn bond(&mut self, id: FunctionId, activation: &Activation) -> Option<Rc<Bond>> {
        let graph = self.bound.graph.clone()?;
        if self.bound.prelude.contains(&(id.0 as usize)) {
            self.bound.entering.clear();
        }
        let position = (id.0 as usize).checked_sub(self.bound.first).filter(|position| self.bound.first > 0 && *position < graph.count)?;
        let is_own = |key: &ContextKey| graph.source(key.function) == Some(position) && is_of(&graph, key, activation);

        let bond = self.bond_of(&graph, is_own)?;
        if let Some(function) = activation.function.as_ref().filter(|function| function.id == id && function.has_statics()) {
            let class = graph.called(bond.function).map(|(scope, _)| scope);
            self.own_statics(function, (position, class));
        }

        Some(bond)
    }

    fn own_statics(&mut self, function: &Rc<Function>, place: (usize, Option<Name>)) {
        match self.bound.owners.iter().find(|(own, _)| Rc::ptr_eq(own, function)).map(|(_, place)| place) {
            Some(known) if *known != place => self.find("a static variable", Result::Hole, function.signature.line, "one variable with two places"),
            Some(_) => {}
            None => self.bound.owners.push((function.clone(), place)),
        }
    }

    pub fn made_bond(&mut self, function: FunctionId) -> Option<Rc<Bond>> {
        let graph = self.bound.graph.clone()?;

        self.bond_of(&graph, |key| key.function == function)
    }

    fn bond_of(&mut self, graph: &Graph, is_own: impl Fn(&ContextKey) -> bool) -> Option<Rc<Bond>> {
        let all = (0..).map(ContextId).zip(&graph.contexts).filter(|(_, key)| is_own(key));
        let mut contexts: Vec<_> = all.map(|(context, _)| context).collect();
        let entered: Vec<_> = contexts.iter().copied().filter(|context| self.bound.entering.contains(context)).collect();
        if !entered.is_empty() {
            self.bound.entering.clear();
            contexts = entered;
        }
        if self.is_from_outside() {
            contexts.retain(|context| graph.facts.exits[context.0 as usize].is_outside);
        }
        let function = graph.contexts[contexts.first()?.0 as usize].function;

        let alive = if self.bound.watch.is_quiet { vec![] } else { contexts.clone() };

        Some(Rc::new(Bond { function, ready: graph.ready[&function].clone(), alive: RefCell::new(alive), contexts, chosen: OnceCell::new() }))
    }

    pub fn is_from_outside(&self) -> bool {
        self.stack.iter().rev().nth(1).is_some_and(|caller| caller.path.as_deref() == Some(OUTSIDE))
    }

    pub fn context(&self, frame: &Frame, bond: &Bond) -> Option<ContextId> {
        let chosen = *bond.chosen.get_or_init(|| {
            let graph = self.bound.graph.as_ref()?;
            let is_possible = |context: &&ContextId| self.agrees(graph, &graph.contexts[context.0 as usize], frame);

            bond.contexts.iter().filter(is_possible).max_by_key(|context| graph.contexts[context.0 as usize].given.len()).copied()
        });
        let alive = bond.alive.borrow();

        chosen.filter(|context| alive.contains(context)).or(alive.first().copied())
    }

    fn agrees(&self, graph: &Graph, key: &ContextKey, frame: &Frame) -> bool {
        let routine = &frame.routine;
        let slots: Vec<_> = routine.captures.iter().chain(&routine.parameters).map(|parameter| parameter.slot).collect();

        key.given.iter().all(|(position, atoms)| {
            let value = slots.get(*position).and_then(|slot| frame.find(*slot)).map(|cell| cell.borrow().clone());

            value.is_some_and(|value| atoms.iter().any(|atom| self.is_function(graph, atom, &value)))
        })
    }

    fn is_function(&self, graph: &Graph, atom: &Atom, value: &Value) -> bool {
        let Value::Object(object) = value else { return false };
        if let Atom::Coroutine(_) = atom {
            return object.generator().is_some();
        }
        let (Some(closure), Some(function)) = (object.closure(), function_of(atom)) else { return false };
        match (&closure.target, graph.source(function)) {
            (Target::User(own), Some(position)) => own.id.0 as usize == position + self.bound.first,
            (target, _) => !matches!(target, Target::User(_)),
        }
    }
}

fn is_of(graph: &Graph, key: &ContextKey, activation: &Activation) -> bool {
    let is_class = |name: &str, class: Option<&Rc<crate::engine::object::Class>>| class.is_some_and(|class| class.name.eq_ignore_ascii_case(name));
    let is_receiver = key.class.as_ref().is_none_or(|class| is_class(class, activation.this.as_ref().map(|this| &this.class)));
    let is_scope =
        graph.called(key.function).is_none_or(|(scope, called)| is_class(&scope, activation.scope.as_ref()) && is_class(&called, activation.late.as_ref()));

    is_receiver && is_scope
}
