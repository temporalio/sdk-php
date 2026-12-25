pub mod bound;
mod call;
mod callable;
mod check;
mod class;
mod compare;
mod convert;
mod declare;
mod deprecated;
mod element;
mod error;
mod evaluate;
mod execute;
mod frame;
mod generator;
mod hook;
mod inherit;
mod iterate;
mod machine;
mod native;
pub mod object;
mod operator;
mod place;
mod property;
mod scope;
pub mod sound;
mod typed;
mod types;

use crate::Report;
use crate::host::{Library, Stop};
use crate::value::{Cell, Name, Unknown, Value};
use bound::choose::OUTSIDE;
use frame::{Activation, Bound, Variables};
use indexmap::IndexMap;
use object::{Class, ClassId, Function};
use std::cell::{Cell as Flag, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};
use twa_ir::graph::FunctionId;
use twa_ir::live::Dead;
use twa_php::declaration::ClassDeclaration;
use twa_php::source::{self, Problem};
use typed::TypedCell;

pub type Outcome<T> = Result<T, Stop>;

const ALL_LEVELS: i64 = 30719;
const STEP_LIMIT: u64 = 20_000_000;
const DEPTH_LIMIT: usize = 3000;

pub struct Engine<'l> {
    library: &'l dyn Library,
    printed: Vec<u8>,
    unknown: Option<Unknown>,
    compiled: Vec<Rc<source::Function>>,
    dead: HashMap<u32, Rc<Vec<Dead>>>,
    functions: HashMap<Name, Rc<Function>>,
    classes: HashMap<Name, Rc<Class>>,
    classes_by_id: IndexMap<ClassId, Rc<Class>>,
    next_class: ClassId,
    absent: RefCell<Vec<Name>>,
    linking: Vec<Name>,
    is_early: bool,
    is_postponed: bool,
    constants: HashMap<Name, Value>,
    globals: Rc<RefCell<Variables>>,
    stack: Vec<Rc<Activation>>,
    reporting: i64,
    error_handlers: Vec<(Option<Value>, i64)>,
    exception_handlers: Vec<Option<Value>>,
    loaders: Vec<Bound>,
    loading: HashSet<Name>,
    steps: u64,
    main_statics: RefCell<IndexMap<Name, Cell>>,
    typed: Vec<TypedCell>,
    references: Vec<Weak<RefCell<Value>>>,
    early: Vec<*const ClassDeclaration>,
    is_ending: bool,
    is_changing: bool,
    bound: bound::State,
}

pub fn run(source: &[u8], path: &str, library: &dyn Library) -> Report {
    run_with(source, path, library, bound::State::default()).0
}

fn run_with(source: &[u8], path: &str, library: &dyn Library, bound: bound::State) -> (Report, bound::State) {
    object::reset();
    let mut engine = Engine {
        library,
        printed: vec![],
        unknown: None,
        compiled: vec![],
        dead: HashMap::new(),
        functions: HashMap::new(),
        classes: HashMap::new(),
        classes_by_id: IndexMap::new(),
        next_class: 0,
        absent: RefCell::default(),
        linking: vec![],
        is_early: false,
        is_postponed: false,
        constants: HashMap::new(),
        globals: Rc::default(),
        stack: vec![],
        reporting: ALL_LEVELS,
        error_handlers: vec![],
        exception_handlers: vec![],
        loaders: vec![],
        loading: HashSet::new(),
        steps: 0,
        main_statics: RefCell::default(),
        typed: vec![],
        references: vec![],
        early: vec![],
        is_ending: false,
        is_changing: false,
        bound,
    };
    let result = engine.boot().and_then(|()| engine.program(source, path));
    if let Err(stop) = result {
        let line = engine.stack.last().map_or(0, |activation| activation.line.get());
        let reason = if let Stop::Unknown(reason) = stop { reason } else { format!("{stop:?}") };
        engine.unknown.get_or_insert(Unknown { line, kind: "FunctionCall".into(), reason });
    }
    let state = std::mem::take(&mut engine.bound);
    let (printed, unknown) = (std::mem::take(&mut engine.printed), engine.unknown.take());
    drop(engine);
    object::reset();

    (Report { printed, unknown }, state)
}

impl Engine<'_> {
    fn add_outside(&mut self) -> Outcome<()> {
        let source = std::mem::take(&mut self.bound.outside);
        if source.is_empty() {
            return Ok(());
        }
        let Ok(compiled) = source::compile(&source, &OUTSIDE.into(), self.compiled.len() as u32) else { panic!("the code from outside") };
        let first = self.compiled.len();
        self.compiled.extend(compiled.functions.into_iter().map(Rc::new));
        self.bound.prelude = first..self.compiled.len();
        let activation = self.main_activation(Some(&OUTSIDE.into()), false);
        self.stack.push(activation.clone());
        let mut frame = self.frame(compiled.main, activation)?;
        self.execute(&mut frame)?;
        self.stack.clear();
        self.globals = Rc::default();

        Ok(())
    }

    fn program(&mut self, source: &[u8], path: &str) -> Outcome<()> {
        self.add_outside()?;
        let path: Name = path.into();
        self.stack.push(self.main_activation(Some(&path), false));
        let result = match source::compile(source, &path, self.compiled.len() as u32) {
            Ok(compiled) => self.main(compiled, &path),
            Err(Problem::Parse(line, message)) => Err(self.show("Parse error", message.as_bytes(), &path, line).err().unwrap_or(Stop::Fatal)),
            Err(Problem::Fatal(line, message)) => Err(self.fatal_at(message, &path, line)),
            Err(Problem::Unknown(line, reason)) => {
                self.unknown = Some(Unknown { line, kind: "Parse".into(), reason: reason.clone() });

                Err(Stop::Unknown(reason))
            }
        };
        let is_open = matches!(result, Ok(()) | Err(Stop::Exit | Stop::Thrown(_)));
        match result {
            Ok(()) | Err(Stop::Exit | Stop::Fatal) => {}
            Err(Stop::Thrown(error)) => self.handle_uncaught(error)?,
            Err(stop) => return Err(stop),
        }

        self.shut_down(is_open)
    }

    fn main(&mut self, compiled: source::Compiled, path: &Name) -> Outcome<()> {
        if compiled.notices.iter().any(|notice| notice.number() != compiled.notices[0].number()) {
            return Err(self.unknown("InlineHtml", "the order of the notices of the scanner and the compiler"));
        }
        for notice in &compiled.notices {
            self.report_at(notice.number(), &notice.message, path, notice.line)?;
        }
        let is_strict = compiled.functions[0].signature.is_strict;
        self.bound.first = self.compiled.len();
        self.compiled.extend(compiled.functions.into_iter().map(Rc::new));
        let activation = self.main_activation(Some(path), is_strict);
        self.stack = vec![activation.clone()];
        let mut frame = self.frame(compiled.main, activation)?;

        self.execute(&mut frame).map(drop)
    }

    fn main_activation(&self, path: Option<&Name>, is_strict: bool) -> Rc<Activation> {
        Rc::new(Activation {
            name: None,
            function: None,
            path: path.cloned(),
            line: Flag::new(0),
            variables: self.globals.clone(),
            this: None,
            scope: None,
            late: None,
            arguments: RefCell::default(),
            named: vec![],
            closure: None,
            is_strict,
            is_hidden: false,
        })
    }

    fn handle_uncaught(&mut self, error: Value) -> Outcome<()> {
        self.stack = vec![self.main_activation(None, false)];
        let Some(handler) = self.exception_handlers.last_mut().and_then(Option::take) else { return self.show_uncaught(&error) };
        match self.call_value(&handler, vec![error].into()) {
            Err(Stop::Thrown(error)) => self.handle_uncaught(error),
            Err(Stop::Exit | Stop::Fatal) => Ok(()),
            result => result.map(drop),
        }
    }

    fn show_uncaught(&mut self, error: &Value) -> Outcome<()> {
        self.stack.truncate(1);
        match self.uncaught(error) {
            Err(Stop::Fatal) => Ok(()),
            result => result,
        }
    }

    fn shut_down(&mut self, is_open: bool) -> Outcome<()> {
        self.stack = vec![self.main_activation(None, false)];
        if !is_open {
            object::doomed();

            return Ok(());
        }
        match self.destroy_all() {
            Err(Stop::Thrown(error)) => self.handle_uncaught(error),
            Err(Stop::Exit | Stop::Fatal) => Ok(()),
            result => result,
        }
    }

    fn destroy_all(&mut self) -> Outcome<()> {
        self.destroy_doomed()?;
        self.is_ending = true;
        object::keep_numbers();
        loop {
            let last = {
                let mut globals = self.globals.borrow_mut();
                let found = globals.cells.values().rposition(|cell| cell.as_ref().is_some_and(is_sole_object));

                found.and_then(|position| globals.cells[position].take())
            };
            let Some(cell) = last else { break };
            drop(cell);
            self.destroy_doomed()?;
        }
        let mut position = 0;
        while let Some(found) = object::alive_at(position) {
            position += 1;
            if let Some(object) = found.filter(|object| object.needs_end()) {
                let result = self.destruct(&object);
                self.settled(result, true)?;
            }
        }

        self.destroy_doomed()
    }

    pub fn write(&mut self, text: &[u8]) -> Outcome<()> {
        self.printed.extend_from_slice(text);

        Ok(())
    }

    fn dead(&mut self, id: FunctionId) -> Rc<Vec<Dead>> {
        let routine = &self.compiled[id.0 as usize].routine;

        self.dead.entry(id.0).or_insert_with(|| Rc::new(twa_ir::live::dead(&routine.blocks))).clone()
    }
}

fn is_sole_object(cell: &Cell) -> bool {
    let is_sole = Rc::strong_count(cell) == 1 && Rc::weak_count(cell) == 0;

    is_sole && matches!(&*cell.borrow(), Value::Object(object) if Rc::strong_count(object) == 1)
}
