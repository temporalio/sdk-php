use super::bound::graph::Bond;
use super::iterate::Iterator;
use super::object::{Class, Closure, Function, Inner, Instance, Target};
use crate::value::{Cell, Name, Object, Slot, Value};
use indexmap::IndexMap;
use std::cell::{Cell as Flag, RefCell};
use std::rc::Rc;
use twa_ir::graph::{BlockId, FunctionId, Line};
use twa_ir::live::Dead;
use twa_php::declaration::Declaration;
use twa_php::late::{Instruction, Late, Routine, Step};

#[derive(Default)]
pub struct Variables {
    pub cells: IndexMap<Name, Option<Cell>>,
}

pub struct Activation {
    pub name: Option<Name>,
    pub function: Option<Rc<Function>>,
    pub path: Option<Name>,
    pub line: Flag<Line>,
    pub variables: Rc<RefCell<Variables>>,
    pub this: Option<Object>,
    pub scope: Option<Rc<Class>>,
    pub late: Option<Rc<Class>>,
    pub arguments: RefCell<Vec<Slot>>,
    pub named: Vec<(Name, Slot)>,
    pub closure: Option<Object>,
    pub is_strict: bool,
    pub is_hidden: bool,
}

#[derive(Clone)]
pub struct Bound {
    pub target: Target,
    pub this: Option<Object>,
    pub scope: Option<Rc<Class>>,
    pub late: Option<Rc<Class>>,
    pub closure: Option<Object>,
    pub captures: Vec<Held>,
    pub created: Option<Object>,
    pub is_direct: bool,
}

#[derive(Clone, Default)]
pub enum Held {
    #[default]
    Empty,
    Value(Value),
    Cell(Cell),
    Call(Box<Bound>),
    Iterator(Rc<RefCell<Iterator>>),
}

pub struct Frame {
    pub id: FunctionId,
    pub bond: Option<Rc<Bond>>,
    pub step: usize,
    pub routine: Rc<Routine>,
    pub dead: Rc<Vec<Dead>>,
    pub activation: Rc<Activation>,
    pub places: Option<Vec<usize>>,
    pub registers: Vec<Held>,
    pub block: BlockId,
    pub silenced: Vec<i64>,
}

#[derive(Default)]
pub struct Arguments {
    pub positional: Vec<Option<Slot>>,
    pub named: Vec<(Name, Slot)>,
}

impl From<Vec<Value>> for Arguments {
    fn from(values: Vec<Value>) -> Self {
        Self { positional: values.into_iter().map(|value| Some(Slot::Value(value))).collect(), named: vec![] }
    }
}

impl Bound {
    pub fn plain(target: Target) -> Self {
        Self { target, this: None, scope: None, late: None, closure: None, captures: vec![], created: None, is_direct: false }
    }

    pub fn of_closure(object: &Object, closure: &Closure) -> Self {
        Self {
            target: closure.target.clone(),
            this: closure.this.clone(),
            scope: closure.scope.clone(),
            late: closure.late.clone(),
            closure: Some(object.clone()),
            captures: closure.captures.clone(),
            created: None,
            is_direct: false,
        }
    }

    pub fn function(&self) -> Option<&Rc<Function>> {
        match &self.target {
            Target::User(function) => Some(function),
            Target::Library(_) | Target::Magic(..) | Target::Property { .. } | Target::Nothing => None,
        }
    }
}

impl Held {
    pub fn value(&self) -> Value {
        match self {
            Self::Value(value) => value.clone(),
            Self::Cell(cell) => cell.borrow().clone(),
            Self::Empty | Self::Call(_) | Self::Iterator(_) => Value::Null,
        }
    }

    pub fn into_value(self) -> Value {
        match self {
            Self::Value(value) => value,
            other => other.value(),
        }
    }

    pub fn into_slot(self) -> Slot {
        match self {
            Self::Cell(cell) => Slot::Reference(cell),
            other => Slot::Value(other.into_value()),
        }
    }
}

impl From<Value> for Held {
    fn from(value: Value) -> Self {
        Self::Value(value)
    }
}

pub fn closure_object(class: Rc<Class>, closure: Closure) -> Object {
    Instance::create(class, vec![], Inner::Closure(Rc::new(closure)))
}

impl Frame {
    pub fn is_declaring(&self) -> bool {
        let is_constant =
            |step: &Step| matches!(&step.instruction, Instruction::Late(Late::Declare(declared, _)) if matches!(**declared, Declaration::Constant(_)));

        self.routine.blocks[self.block].steps.iter().any(is_constant)
    }
}
