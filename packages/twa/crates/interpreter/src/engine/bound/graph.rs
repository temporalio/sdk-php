use super::widen::{plain, widened};
use crate::engine::sound::Facts;
use crate::value::Name;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use twa_ir::effect::Effect;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Creation, FunctionId, Operand, Reach, Row};
use twa_ir::live::{Dead, dead};
use twa_ir::value::{Atom, Content};
use twa_ir::values::{Bound, BoundRoutine, ContextKey, Engine, Entry, Language};
use twa_php::bind::{Bind, Library, Made, Request, Steps};
use twa_php::index::Index;
use twa_php::index::class::Class;
use twa_php::late::{Instruction, Routine, Step};

pub type Place = (ContextId, usize, usize);

pub struct Ready {
    pub routine: Rc<Routine>,
    pub dead: Rc<Vec<Dead>>,
}

pub struct Bond {
    pub function: FunctionId,
    pub ready: Rc<Ready>,
    pub contexts: Vec<ContextId>,
    pub chosen: OnceCell<Option<ContextId>>,
    pub alive: RefCell<Vec<ContextId>>,
}

pub struct Graph {
    pub first: u32,
    pub count: usize,
    pub made: HashMap<FunctionId, Made>,
    pub ready: HashMap<FunctionId, Rc<Ready>>,
    pub contexts: Vec<ContextKey>,
    pub steps: HashMap<Place, Vec<Step>>,
    pub calls: HashMap<Place, BTreeSet<ContextId>>,
    pub facts: Facts,
}

struct NoLibrary;

impl Library for NoLibrary {
    fn owner<'c>(&self, _: &'c Class, _: &str) -> Option<&'c Class> {
        None
    }

    fn has_function(&self, _: &str) -> bool {
        false
    }

    fn call(&self, _: &Request<'_>, steps: &mut Steps<'_>) -> Operand {
        steps.unknown("Library", "no library", Reach::Frame)
    }

    fn effect(&self, _: &Row, _: &[Content]) -> Option<Effect> {
        None
    }

    fn is_stub(&self, _: &str) -> bool {
        false
    }
}

impl Graph {
    pub fn of(index: &Index, path: &str) -> Option<Self> {
        let unit = index.file(path).ok()?;
        let bind = Bind::new(index, &NoLibrary);
        let mut engine = Engine::new(&bind, &[Entry { function: unit.main, receiver: None, arguments: vec![] }]);
        let bound = engine.bound();
        let facts = Facts::of(&mut engine, &bound);
        let routines = index.routines();
        let is_own = |function: &Rc<twa_php::source::Function>| *function.signature.path == *path;
        let first = routines.iter().position(is_own)? as u32;
        let count = routines.iter().filter(|function| is_own(function)).count();
        let mut graph =
            Self { first, count, made: HashMap::new(), ready: HashMap::new(), contexts: vec![], steps: HashMap::new(), calls: HashMap::new(), facts };
        graph.read(&bind, &bound);

        Some(graph)
    }

    fn read(&mut self, bind: &Bind<'_>, bound: &Bound) {
        for (position, routine) in bound.routines().enumerate() {
            let context = ContextId(position as u32);
            self.contexts.push(routine.key.clone());
            self.know(bind, routine.key.function);
            for (_, atoms) in &routine.key.given {
                atoms.iter().filter_map(function_of).for_each(|function| self.know(bind, function));
            }
            self.add_ready(bind, routine.key.function);
            self.read_calls(context, routine);
        }
        self.read_steps(bind);
    }

    fn add_ready(&mut self, bind: &Bind<'_>, function: FunctionId) {
        if self.ready.contains_key(&function) {
            return;
        }
        let mut routine = plain(&bind.routine(function));
        for parameter in &mut routine.parameters {
            if let Some(default) = &mut parameter.default {
                self.know(bind, *default);
                *default = self.source(*default).map_or(*default, |position| FunctionId(self.first + position as u32));
            }
        }
        let ready = Ready { dead: Rc::new(dead(&routine.blocks)), routine: Rc::new(routine) };
        self.ready.insert(function, Rc::new(ready));
    }

    fn read_calls(&mut self, context: ContextId, routine: &BoundRoutine) {
        for (site, contexts) in &routine.calls {
            let place = self.facts.origin(context, site.block, site.step);
            self.calls.entry(place).or_default().extend(contexts);
        }
    }

    fn read_steps(&mut self, bind: &Bind<'_>) {
        for (place, steps) in &self.facts.steps {
            self.steps.insert(*place, steps.iter().map(widened).collect());
        }
        let known: Vec<_> = self.steps.values().flatten().flat_map(|step| functions(&step.instruction)).collect();
        known.into_iter().for_each(|function| self.know(bind, function));
    }

    fn know(&mut self, bind: &Bind<'_>, function: FunctionId) {
        if let Some(made) = bind.made(function) {
            self.made.insert(function, made);
        }
    }

    pub fn source(&self, function: FunctionId) -> Option<usize> {
        let own = match self.made.get(&function) {
            Some(Made::Scoped { function, .. }) => *function,
            Some(_) => return None,
            None => function,
        };

        own.0.checked_sub(self.first).map(|position| position as usize).filter(|position| *position < self.count)
    }

    pub fn called(&self, function: FunctionId) -> Option<(Name, Name)> {
        match self.made.get(&function) {
            Some(Made::Scoped { scope, called, .. }) => Some((scope.class.clone(), called.clone())),
            _ => None,
        }
    }
}

pub fn function_of(atom: &Atom) -> Option<FunctionId> {
    match atom {
        Atom::Function(function) | Atom::Closure(_, function) | Atom::Method(_, function) => Some(*function),
        Atom::Constant(_) | Atom::Object(..) | Atom::Cell(_) | Atom::Coroutine(_) => None,
    }
}

fn functions(instruction: &Instruction) -> Vec<FunctionId> {
    let operands = instruction.operands();
    let mut all: Vec<_> = operands.iter().filter_map(|operand| if let Operand::Function(function) = operand { Some(*function) } else { None }).collect();
    match instruction {
        Instruction::New(Creation::Closure { function, .. }) => all.push(*function),
        Instruction::New(Creation::Method { targets, .. }) => all.extend(targets.iter().map(|(_, function)| *function)),
        _ => {}
    }

    all
}
