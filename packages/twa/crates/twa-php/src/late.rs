use crate::declaration::Declaration;
use crate::rows::{Inclusion, Relative};
use std::fmt::{Display, Formatter, Result};
use std::rc::Rc;
use twa_ir::graph::{self, Argument, LateBase, LateForm, Name, Operand, Slot};

pub type Place = graph::Place<Late>;
pub type Base = graph::Base<Late>;
pub type Instruction = graph::Instruction<Late>;
pub type Step = graph::Step<Late>;
pub type Block = graph::Block<Late>;
pub type Routine = graph::Routine<Late>;

#[derive(Clone, Debug)]
pub enum ClassReference {
    Named(Name),
    Relative(Relative),
    Value(Operand),
}

#[derive(Clone, Debug)]
pub enum LatePlace {
    NamedSlot(Operand),
    Global(Operand),
    Globals,
    Permanent(Name),
    ClassField { class: ClassReference, name: Operand },
}

#[derive(Clone, Debug)]
pub enum Callee {
    Function(Vec<Name>),
    Value(Operand),
    Method { receiver: Operand, name: Operand },
    ClassMethod { class: ClassReference, name: Operand },
    Above { class: Name, name: Operand, object: Option<Operand>, is_forward: bool },
    ParentHook { property: Name, is_set: bool },
    New(ClassReference),
}

#[derive(Clone, Debug)]
pub enum Passed {
    Value(Operand),
    Result(Operand),
    Place(Place),
    Temporary(Operand),
    Spread(Operand),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Iteration {
    Start,
    StartShared,
    Next,
    Item,
    SharedItem,
    Key,
}

#[derive(Clone, Debug)]
pub struct Called {
    pub callee: Callee,
    pub arguments: Vec<Argument>,
    pub places: Vec<(usize, Place)>,
    pub fixed: Vec<usize>,
    pub is_weak: bool,
}

#[derive(Clone, Debug)]
pub struct Given {
    pub callee: Callee,
    pub position: usize,
    pub name: Option<Name>,
    pub place: Place,
}

#[derive(Clone, Debug)]
pub enum Late {
    Prepare(Callee),
    Pass { target: Operand, position: usize, name: Option<Name>, passed: Passed },
    Constant(Vec<Name>),
    ClassConstant { class: ClassReference, name: Operand },
    InstanceOf(Operand, Vec<ClassReference>),
    Clone(Operand),
    Callable(Operand),
    Iterate(Iteration, Passed, Slot),
    Declare(Rc<Declaration>, Option<Operand>),
    Evaluate(Inclusion, Operand),
    Result(Operand),
    Access { instruction: Box<Instruction>, is_first: bool },
    Give(Box<Given>),
    Call(Box<Called>),
}

impl Called {
    fn operands(&self) -> Vec<&Operand> {
        self.callee.operands().into_iter().chain(self.arguments.iter().map(Argument::operand)).collect()
    }
}

impl ClassReference {
    fn operand(&self) -> Option<&Operand> {
        match self {
            Self::Value(operand) => Some(operand),
            Self::Named(_) | Self::Relative(_) => None,
        }
    }
}

impl LateBase for LatePlace {
    fn operands(&self) -> Vec<&Operand> {
        match self {
            Self::NamedSlot(operand) | Self::Global(operand) => vec![operand],
            Self::ClassField { class, name } => class.operand().into_iter().chain([name]).collect(),
            Self::Globals | Self::Permanent(_) => vec![],
        }
    }
}

impl Passed {
    fn operand(&self) -> Option<&Operand> {
        match self {
            Self::Value(operand) | Self::Result(operand) | Self::Temporary(operand) | Self::Spread(operand) => Some(operand),
            Self::Place(_) => None,
        }
    }

    fn place(&self) -> Option<&Place> {
        match self {
            Self::Place(place) => Some(place),
            Self::Value(_) | Self::Result(_) | Self::Temporary(_) | Self::Spread(_) => None,
        }
    }
}

impl Callee {
    fn operands(&self) -> Vec<&Operand> {
        match self {
            Self::Function(_) | Self::ParentHook { .. } => vec![],
            Self::Value(operand) => vec![operand],
            Self::Method { receiver, name } => vec![receiver, name],
            Self::ClassMethod { class, name } => class.operand().into_iter().chain([name]).collect(),
            Self::Above { name, object, .. } => std::iter::once(name).chain(object).collect(),
            Self::New(class) => class.operand().into_iter().collect(),
        }
    }
}

impl LateForm for Late {
    type Base = LatePlace;

    fn operands(&self) -> Vec<&Operand> {
        match self {
            Self::Prepare(callee) => callee.operands(),
            Self::Pass { target, passed, .. } => std::iter::once(target).chain(passed.operand()).collect(),
            Self::Constant(_) => vec![],
            Self::ClassConstant { class, name } => class.operand().into_iter().chain([name]).collect(),
            Self::InstanceOf(value, classes) => std::iter::once(value).chain(classes.iter().filter_map(ClassReference::operand)).collect(),
            Self::Clone(operand) | Self::Callable(operand) | Self::Evaluate(_, operand) | Self::Result(operand) => vec![operand],
            Self::Iterate(_, passed, _) => passed.operand().into_iter().collect(),
            Self::Declare(_, operand) => operand.iter().collect(),
            Self::Access { instruction, .. } => instruction.operands(),
            Self::Give(given) => given.callee.operands(),
            Self::Call(called) => called.operands(),
        }
    }

    fn places(&self) -> Vec<&Place> {
        match self {
            Self::Pass { passed, .. } | Self::Iterate(_, passed, _) => passed.place().into_iter().collect(),
            Self::Access { instruction, .. } => instruction.places(),
            Self::Give(given) => vec![&given.place],
            Self::Call(called) => called.places.iter().map(|(_, place)| place).collect(),
            Self::Prepare(_)
            | Self::Constant(_)
            | Self::ClassConstant { .. }
            | Self::InstanceOf(..)
            | Self::Clone(_)
            | Self::Callable(_)
            | Self::Declare(..)
            | Self::Evaluate(..)
            | Self::Result(_) => vec![],
        }
    }
}

impl Display for ClassReference {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::Named(name) => formatter.write_str(name),
            Self::Relative(relative) => formatter.write_str(relative.name()),
            Self::Value(operand) => operand.fmt(formatter),
        }
    }
}

impl Display for LatePlace {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::NamedSlot(name) => write!(formatter, "slot named {name}"),
            Self::Global(name) => write!(formatter, "global named {name}"),
            Self::Globals => formatter.write_str("globals"),
            Self::Permanent(name) => write!(formatter, "permanent {name}"),
            Self::ClassField { class, name } => write!(formatter, "{class}::{name}"),
        }
    }
}

impl Display for Callee {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::Function(names) => formatter.write_str(&names.join(" or ")),
            Self::Value(operand) => operand.fmt(formatter),
            Self::Method { receiver, name } => write!(formatter, "{receiver}.{name}"),
            Self::ClassMethod { class, name } => write!(formatter, "{class}::{name}"),
            Self::Above { class, name, object: Some(object), .. } => write!(formatter, "{class}::{name} of {object}"),
            Self::Above { class, name, object: None, .. } => write!(formatter, "{class}::{name}"),
            Self::ParentHook { property, is_set } => write!(formatter, "parent::{property}::{}", if *is_set { "set" } else { "get" }),
            Self::New(class) => write!(formatter, "new {class}"),
        }
    }
}

impl Display for Passed {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::Value(operand) => operand.fmt(formatter),
            Self::Result(operand) => write!(formatter, "result {operand}"),
            Self::Place(place) => write!(formatter, "place {place}"),
            Self::Temporary(operand) => write!(formatter, "temporary {operand}"),
            Self::Spread(operand) => write!(formatter, "...{operand}"),
        }
    }
}

impl Display for Late {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::Prepare(callee) => write!(formatter, "prepare {callee}"),
            Self::Pass { target, position, name, passed } => {
                let key = name.as_ref().map_or_else(|| position.to_string(), ToString::to_string);

                write!(formatter, "pass {target} {key}: {passed}")
            }
            Self::Constant(names) => write!(formatter, "constant {}", names.join(" or ")),
            Self::ClassConstant { class, name } => write!(formatter, "constant {class}::{name}"),
            Self::InstanceOf(value, classes) => {
                let classes: Vec<_> = classes.iter().map(ToString::to_string).collect();

                write!(formatter, "instance {value} of {}", classes.join(" or "))
            }
            Self::Clone(object) => write!(formatter, "clone {object}"),
            Self::Callable(target) => write!(formatter, "callable {target}"),
            Self::Iterate(iteration, passed, slot) => write!(formatter, "iterate {iteration:?} {passed} ${slot}"),
            Self::Declare(declaration, None) => write!(formatter, "declare {declaration}"),
            Self::Declare(declaration, Some(value)) => write!(formatter, "declare {declaration} {value}"),
            Self::Evaluate(inclusion, operand) => write!(formatter, "{} {operand}", inclusion.name()),
            Self::Result(operand) => write!(formatter, "result {operand}"),
            Self::Access { instruction, .. } => instruction.fmt(formatter),
            Self::Give(given) => {
                let key = given.name.as_ref().map_or_else(|| given.position.to_string(), ToString::to_string);

                write!(formatter, "give {} {key}: {}", given.callee, given.place)
            }
            Self::Call(called) => {
                let arguments: Vec<_> = called.arguments.iter().map(ToString::to_string).collect();

                write!(formatter, "call {} ({})", called.callee, arguments.join(", "))
            }
        }
    }
}

impl From<Late> for Instruction {
    fn from(late: Late) -> Self {
        Self::Late(late)
    }
}
