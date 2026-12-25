use super::cover::{Cover, Verdict, is_cell};
use super::real::Real;
use super::{Proof, Violation};
use crate::engine::Engine;
use crate::engine::bound::choose::OUTSIDE;
use crate::engine::bound::graph::{Graph, Place};
use crate::engine::frame::{Frame, Held};
use crate::engine::object::{Instance, Object};
use crate::host::Stop;
use crate::value::Value;
use std::collections::{BTreeSet, HashMap};
use std::rc::{Rc, Weak};
use twa_ir::engine::ContextId;
use twa_ir::graph::{FunctionId, Instruction, Nothing, Place as Path, Site};

const PART: u32 = 0;

#[derive(Default)]
pub struct Births {
    own: HashMap<usize, (Weak<Instance>, Site)>,
}

#[derive(Default)]
pub struct Watch {
    pub proof: Proof,
    pub births: Births,
    pub copies: usize,
    expected: Expected,
    pub is_quiet: bool,
}

type Expected = Option<(BTreeSet<ContextId>, u32, String)>;

impl Watch {
    pub fn leave_target(&mut self) -> Expected {
        self.expected.take()
    }

    pub fn enter_target(&mut self, expected: Expected) {
        self.expected = expected;
    }
}

impl Births {
    pub fn add(&mut self, object: &Object, site: Site) {
        self.own.insert(object.id, (Rc::downgrade(object), site));
    }

    pub fn site(&self, object: &Object) -> Option<Site> {
        self.own.get(&object.id).filter(|(own, _)| own.upgrade().is_some_and(|own| Rc::ptr_eq(&own, object))).map(|(_, site)| *site)
    }

    pub fn alive(&self) -> impl Iterator<Item = (Object, Site)> {
        self.own.values().filter_map(|(object, site)| Some((object.upgrade()?, *site)))
    }
}

impl Engine<'_> {
    pub fn enter_quiet(&mut self, frame: &Frame) -> bool {
        let is_outside = frame.activation.path.as_deref() == Some(OUTSIDE);
        let is_dropped = frame.bond.as_ref().map_or(!is_outside, |bond| bond.alive.borrow().is_empty());
        let is_quiet = self.bound.watch.is_quiet || is_dropped;

        std::mem::replace(&mut self.bound.watch.is_quiet, is_quiet)
    }

    pub fn is_watched(&self) -> bool {
        self.bound.graph.is_some() && self.bound.watch.proof.violation.is_none()
    }

    pub fn cover<'a>(&'a self, graph: &'a Graph) -> Cover<'a> {
        Cover { graph, births: &self.bound.watch.births, first: self.bound.first, names: HashMap::new() }
    }

    fn step_text(&self, frame: &Frame, position: usize) -> String {
        let context = frame.bond.as_ref().and_then(|bond| bond.alive.borrow().first().copied());
        let steps = context.and_then(|context| self.bound.graph.as_ref()?.facts.steps.get(&(context, frame.block, position)));

        steps.map(|steps| steps.iter().map(|step| short(&step.instruction)).collect::<Vec<_>>().join(" ")).unwrap_or_default()
    }

    pub fn violate(&mut self, claim: &'static str, line: u32, place: String, detail: impl Into<String>) {
        self.bound.watch.proof.violation.get_or_insert_with(|| Violation { claim, line, place, detail: detail.into() });
    }

    pub fn watch(&mut self, frame: &Frame, position: usize, line: u32) {
        let (Some(bond), Some(graph)) = (frame.bond.clone().filter(|_| self.is_watched()), self.bound.graph.clone()) else { return };
        let (mut first, mut kept) = (None, vec![]);
        for context in bond.alive.borrow().iter().copied() {
            match self.compare(&graph, (context, frame.block, position), frame) {
                Ok(()) => kept.push(context),
                Err(wrong) => drop(first.get_or_insert(wrong)),
            }
        }
        self.bound.watch.proof.steps += u64::from(!bond.alive.borrow().is_empty());
        match first.filter(|_| kept.is_empty()) {
            Some((claim, detail)) => self.violate(claim, line, title(frame, position), detail),
            None => *bond.alive.borrow_mut() = kept,
        }
    }

    fn compare(&self, graph: &Graph, place: Place, frame: &Frame) -> Verdict {
        let Some(seen) = graph.facts.seen.get(&place) else { return Err(("a reached step", "the engine says that this step does not run".into())) };

        self.cover(graph).state(seen, frame, (place.1, place.2) == (0, 0))
    }

    pub fn watch_raise(&mut self, frame: &Frame, position: usize, stop: &Stop, line: u32) {
        let Stop::Thrown(error) = stop else { return };
        let (Some(bond), Some(graph)) = (frame.bond.clone().filter(|_| self.is_watched()), self.bound.graph.clone()) else { return };
        let is_known = |context: &ContextId| graph.facts.raises.contains(&(*context, frame.block, position));
        if !bond.alive.borrow().is_empty() && !bond.alive.borrow().iter().any(is_known) {
            let detail =
                format!("the engine says that this step raises nothing, and it raises {} :: {}", self.message_of(error), self.step_text(frame, position));
            self.violate("an exception", line, title(frame, position), detail);
        }
    }

    pub fn watch_exit(&mut self, frame: &Frame, result: Result<&Held, &Stop>, line: u32) {
        let (Some(bond), Some(graph)) = (frame.bond.clone().filter(|_| self.is_watched()), self.bound.graph.clone()) else { return };
        let (claim, value) = match result {
            Ok(held) => ("a result", Real::of_register(held)),
            Err(Stop::Thrown(error)) => ("an exception that leaves", Some(Real::Value(error.clone()))),
            Err(_) => return,
        };
        let is_main = result.is_ok() && frame.activation.function.is_none();
        let Some(real) = value.map(Real::plain).filter(|_| !is_main) else { return };
        let mut first = None;
        for context in bond.alive.borrow().iter() {
            let exits = &graph.facts.exits[context.0 as usize];
            let exit = if result.is_ok() { &exits.returned } else { &exits.raised };
            let verdict = match exit {
                None => Err((claim, format!("{}, and the engine says that there is none", real.text()))),
                Some(exit) if is_cell(&exit.content) => Ok(()),
                Some(exit) => self.cover(&graph).inside(claim, "it", &exit.content, &real),
            };
            match verdict {
                Ok(()) => return,
                Err(wrong) => drop(first.get_or_insert(wrong)),
            }
        }
        if let Some((claim, detail)) = first {
            self.violate(claim, line, title(frame, frame.step), detail);
        }
    }

    fn message_of(&self, error: &Value) -> String {
        let Value::Object(object) = error else { return Real::Value(error.clone()).text() };
        let message = super::print::field(object, b"message").map(|message| message.text()).unwrap_or_default();

        format!("{} {message}", object.class.name)
    }

    pub fn watch_birth(&mut self, function: FunctionId, place: Place, part: usize, held: &Held) {
        if let Held::Value(Value::Object(object)) = held {
            let site = Site { function, block: place.1 as u32, step: place.2 as u32, part: part as u32 + PART };
            self.bound.watch.births.add(object, site);
        }
    }

    pub fn expect_target(&mut self, frame: &Frame) {
        let is_known = frame.bond.as_ref().is_some_and(|bond| !bond.alive.borrow().is_empty());
        self.bound.watch.expected = is_known.then(|| (self.bound.entering.clone(), frame.activation.line.get(), title(frame, frame.step)));
    }

    fn watch_callback(&mut self, frame: &Frame, function: FunctionId) {
        if frame.bond.is_none() && self.is_watched() && self.is_from_outside() && function.0 as usize >= self.bound.first {
            self.violate("a function that unknown code calls", 0, title(frame, 0), "the engine has no context for it");
        }
    }

    pub fn watch_target(&mut self, frame: &Frame, function: FunctionId) {
        let Some((entering, line, place)) = self.bound.watch.expected.take() else { return self.watch_callback(frame, function) };
        let Some(graph) = self.bound.graph.clone().filter(|_| self.is_watched()) else { return };
        let Some(position) = (function.0 as usize).checked_sub(self.bound.first).filter(|position| *position < graph.count) else { return };
        let is_target = |context: &ContextId| graph.source(graph.contexts[context.0 as usize].function) == Some(position);
        if !entering.iter().any(is_target) {
            let name = self.compiled[function.0 as usize].routine.name.clone();
            let known: Vec<_> = entering.iter().map(|context| format!("{:?}", graph.contexts[context.0 as usize])).collect();
            self.violate("a target of a call", line, place, format!("{name} runs, and the engine knows only {known:?}"));
        }
    }
}

fn short(instruction: &Instruction<Nothing>) -> String {
    let place = |place: &Path<Nothing>| {
        let links = place.links.iter().map(|link| format!("{link:?}")).map(|link| link.split(['(', ' ']).next().unwrap_or_default().to_string());

        links.collect::<Vec<_>>().join(".")
    };
    match instruction {
        Instruction::Load(from, row) => format!("Load[{}]{}", place(from), row.name),
        Instruction::Store(into, _) => format!("Store[{}]", place(into)),
        Instruction::Refer(from) => format!("Refer[{}]", place(from)),
        Instruction::Bind(into, _) => format!("Bind[{}]", place(into)),
        Instruction::Unset(from) => format!("Unset[{}]", place(from)),
        Instruction::Compute(row, _) => format!("Compute {}", row.name),
        Instruction::Call(..) => "Call".into(),
        Instruction::New(_) => "New".into(),
        Instruction::Unknown { reason, .. } => format!("Unknown {reason}"),
        Instruction::Late(late) => match *late {},
    }
}

pub fn title(frame: &Frame, position: usize) -> String {
    format!("{} block {} step {position}", frame.routine.name, frame.block)
}
