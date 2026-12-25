mod access;
mod arguments;
mod call;
mod callable;
mod cases;
mod claim;
mod class_constant;
mod clone;
mod constant;
mod content;
mod copied;
mod declare;
mod error;
mod error_handler;
mod evaluate;
mod field;
mod file;
mod filled;
mod fit;
mod forward;
mod frame;
mod give;
mod global;
mod guard;
mod here;
mod hidden;
mod hint;
mod instance_of;
mod iterate;
mod late;
mod lend;
mod library;
mod literal;
mod made;
mod magic;
mod member;
mod named;
mod native;
mod new;
mod operands;
mod outer;
mod pattern;
mod place;
mod public;
mod reach;
mod reached;
mod ready;
mod routine;
mod runs;
mod settings;
mod steps;
mod target;
mod turn;
mod typed;
mod versions;
mod warning;

use crate::declaration::ClassKind;
use crate::index::Index;
use crate::language::{self, Operator};
use crate::late::{Late, Routine};
use instance_of::named;
use made::Table;
use outer::Shared;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use twa_ir::effect::Effect;
use twa_ir::graph::{Constant, FunctionId, Instruction, Key, Name, Nothing, Operand, Register, Row, Slot, Step};
use twa_ir::value::{Classes, Content};
use twa_ir::values::{Destructor, Facts, Guard, HiddenCall, Language, Resolution};

pub use content::content;
pub use global::Global;
pub use library::{Library, Request};
pub use made::Made;
pub use steps::Steps;

pub struct Bind<'a> {
    pub index: &'a Index,
    library: &'a dyn Library,
    made: Rc<Table>,
    ready: Rc<RefCell<HashMap<FunctionId, Rc<Routine>>>>,
    shared: Rc<RefCell<HashMap<FunctionId, Shared>>>,
    public: Rc<RefCell<HashMap<Name, Vec<FunctionId>>>>,
}

impl<'a> Bind<'a> {
    pub fn new(index: &'a Index, library: &'a dyn Library) -> Self {
        Self { index, library, made: Rc::default(), ready: Rc::default(), shared: Rc::default(), public: Rc::default() }
    }

    pub fn with_library(&self, library: &'a dyn Library) -> Self {
        Self { index: self.index, library, made: self.made.clone(), ready: self.ready.clone(), shared: self.shared.clone(), public: self.public.clone() }
    }

    pub fn add(&self, made: Made) -> FunctionId {
        self.made.add(made)
    }

    pub fn made(&self, function: FunctionId) -> Option<Made> {
        self.made.get(function)
    }

    pub fn source(&self, function: FunctionId) -> FunctionId {
        match self.made.get(function) {
            Some(Made::Outside(function)) => self.source(function),
            Some(Made::Scoped { function, .. }) => function,
            _ => function,
        }
    }
}

impl Classes for Bind<'_> {
    fn is_a(&self, class: &str, parent: &str) -> bool {
        let own = self.index.class(class).ok().and_then(|class| self.index.is_a(&class, parent).ok());

        own.unwrap_or_else(|| language::is_a(class, parent))
    }
}

impl Language for Bind<'_> {
    type Late = Late;

    fn routine(&self, function: FunctionId) -> Rc<Routine> {
        if let Some(known) = self.ready.borrow().get(&function) {
            return known.clone();
        }
        let routine = Rc::new(self.ready_routine(function));
        self.ready.borrow_mut().insert(function, routine.clone());

        routine
    }

    fn resolve(&self, step: &Step<Late>, facts: &Facts<'_>, free: Register) -> Resolution {
        let is_unknown = |operand: &&Operand| facts.value(operand).content.is_nothing();
        if step.instruction.operands().iter().any(is_unknown) {
            return Resolution::NoFacts;
        }

        Resolution::Steps(self.late_step(step, Steps::new(facts, free, step.line)))
    }

    fn effect(&self, row: &Row, operands: &[Content]) -> Effect {
        if let Some(answer) = self.instance_answer(row, operands).or_else(|| self.class_answer(row, operands)).or_else(|| self.existence(row, operands)) {
            return Effect::pure(answer);
        }
        if let Some(effect) = self.library.effect(row, operands) {
            return effect;
        }
        let effect = self
            .typed_effect(row, operands)
            .or_else(|| self.claimed_effect(row, operands))
            .unwrap_or_else(|| language::effect(row, operands, self.versions(row)));

        self.with_settings(effect, row, operands)
    }

    fn called(&self, row: &Row, operands: &[Content]) -> Vec<usize> {
        runs::callbacks(row, operands.len())
    }

    fn hidden(&self, row: &Row, operands: &[Content]) -> Vec<HiddenCall> {
        self.hidden_calls(row, operands)
    }

    fn gives_suspended(&self, row: &Row) -> bool {
        runs::gives_suspended(row)
    }

    fn is_apart(&self, row: &Row) -> bool {
        self.library.is_apart(row)
    }

    fn instances(&self, row: &Row, operands: &[Content]) -> Vec<Name> {
        if Operator::of(row) == Some(Operator::InstanceOf) { named(&operands[1..]).unwrap_or_default() } else { vec![] }
    }

    fn parameter(&self, function: FunctionId, position: usize) -> Content {
        match self.made(function) {
            Some(Made::Native(native)) if native.parameters()[position].is_optional => Content::any_or_absent(),
            _ => content(self.parameter_hint(function, position).as_ref()),
        }
    }

    fn named(&self, value: &Content) -> Vec<FunctionId> {
        self.named_functions(value)
    }

    fn key(&self, constant: &Constant) -> Option<Key> {
        crate::index::fold::key(&crate::index::value::Value::Constant(constant.clone()))
    }

    fn field(&self, class: &str, field: &Key) -> Content {
        self.declared_field(class, field)
    }

    fn absent_field(&self, class: &str) -> Content {
        self.field_without_a_value(class)
    }

    fn admitted(&self, class: &str, field: &Key, value: &Content) -> Content {
        self.admitted_content(class, field, value)
    }

    fn is_typed(&self, class: &str, field: &Key) -> bool {
        self.has_typed_field(class, field)
    }

    fn is_typed_global(&self, name: &Name) -> bool {
        self.has_type(name)
    }

    fn keeps(&self, guard: &Guard, value: &Content) -> bool {
        self.is_kept(guard, value)
    }

    fn is_filled(&self, class: &str, field: &Key) -> bool {
        self.is_filled_field(class, field)
    }

    fn global(&self, name: &Name) -> Content {
        self.global_content(name)
    }

    fn methods(&self, class: &str) -> Vec<FunctionId> {
        self.public_methods(class)
    }

    fn global_slot(&self, function: FunctionId, slot: Slot) -> Option<Name> {
        self.shared_name(function, slot)
    }

    fn error_handler(&self) -> Option<Name> {
        Some(Global::ErrorHandler.name())
    }

    fn warns(&self, instruction: &Instruction<Nothing>, facts: &Facts<'_>) -> bool {
        self.warns(instruction, facts)
    }

    fn is_single(&self, class: &str) -> bool {
        self.index.class(class).is_ok_and(|class| class.declaration.kind == ClassKind::Enum)
    }

    fn destructor(&self, class: &str) -> Destructor {
        self.index.class(class).map_or(Destructor::Absent, |class| new::destructor(&class))
    }

    fn is_stub(&self, class: &str) -> bool {
        self.library.is_stub(class)
    }
}

pub fn text(content: &Content) -> Option<Name> {
    match content.single() {
        Some(twa_ir::value::Atom::Constant(Constant::Text(text))) => std::str::from_utf8(text).ok().map(Into::into),
        _ => None,
    }
}
