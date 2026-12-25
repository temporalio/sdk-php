use super::{BlockId, Constant, FunctionId, Line, Name, Place, Row};
use std::fmt::{Debug, Display};
use std::rc::Rc;

pub type Register = usize;
pub type Slot = usize;

#[derive(Clone, Debug, PartialEq)]
pub enum Operand {
    Register(Register),
    Slot(Slot),
    Constant(Constant),
    Function(FunctionId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passing {
    Value,
    Cell,
}

#[derive(Clone, Debug)]
pub enum Argument {
    Value(Operand),
    Named(Name, Operand),
    Spread(Operand),
}

#[derive(Clone, Debug)]
pub enum Creation {
    Object { class: Name, fields: Vec<(Name, Operand)> },
    Closure { function: FunctionId, captures: Vec<Operand> },
    Method { owner: Operand, targets: Vec<(Name, FunctionId)> },
}

pub const LIBRARY: &str = "Library";

#[derive(Clone, Debug)]
pub enum Reach<Late: LateForm> {
    Nothing,
    Values(Vec<Operand>),
    Places(Vec<Operand>, Vec<Place<Late>>),
    Frame,
}

#[derive(Clone, Debug)]
pub enum Instruction<Late: LateForm> {
    Load(Place<Late>, Rc<Row>),
    Store(Place<Late>, Operand),
    Refer(Place<Late>),
    Bind(Place<Late>, Operand),
    Unset(Place<Late>),
    Compute(Rc<Row>, Vec<Operand>),
    New(Creation),
    Call(Operand, Vec<Argument>),
    Unknown { kind: Name, reason: Name, reach: Reach<Late> },
    Late(Late),
}

#[derive(Clone, Debug)]
pub enum End {
    Jump(BlockId),
    Branch { condition: Operand, then: BlockId, otherwise: BlockId },
    Suspend { value: Operand, key: Option<Operand>, delegates: bool, into: Register, next: BlockId },
    Return(Operand),
    Throw(Operand),
    Exit(Operand),
}

#[derive(Clone, Debug)]
pub struct Step<Late: LateForm> {
    pub into: Option<Register>,
    pub instruction: Instruction<Late>,
    pub line: Line,
}

pub trait LateBase: Clone + Debug + Display {
    fn operands(&self) -> Vec<&Operand>;
}

pub trait LateForm: Clone + Debug + Display {
    type Base: LateBase;

    fn operands(&self) -> Vec<&Operand>;

    fn places(&self) -> Vec<&Place<Self>>;
}

#[derive(Clone, Debug)]
pub enum Nothing {}

impl LateBase for Nothing {
    fn operands(&self) -> Vec<&Operand> {
        match *self {}
    }
}

impl LateForm for Nothing {
    type Base = Self;

    fn operands(&self) -> Vec<&Operand> {
        match *self {}
    }

    fn places(&self) -> Vec<&Place<Self>> {
        match *self {}
    }
}

impl Operand {
    pub const ABSENT: Self = Self::Constant(Constant::Absent);
    pub const NULL: Self = Self::Constant(Constant::Null);

    pub fn text(text: impl AsRef<[u8]>) -> Self {
        Self::Constant(Constant::Text(text.as_ref().into()))
    }

    pub fn bool(value: bool) -> Self {
        Self::Constant(Constant::Bool(value))
    }

    pub fn int(value: i64) -> Self {
        Self::Constant(Constant::Int(value))
    }
}

impl Argument {
    pub fn operand(&self) -> &Operand {
        match self {
            Self::Value(value) | Self::Named(_, value) | Self::Spread(value) => value,
        }
    }
}

impl Creation {
    pub fn operands(&self) -> Vec<&Operand> {
        match self {
            Self::Object { fields, .. } => fields.iter().map(|(_, value)| value).collect(),
            Self::Closure { captures, .. } => captures.iter().collect(),
            Self::Method { owner, .. } => vec![owner],
        }
    }
}

impl<Late: LateForm> Instruction<Late> {
    pub fn places(&self) -> Vec<&Place<Late>> {
        match self {
            Self::Load(place, _) | Self::Store(place, _) | Self::Refer(place) | Self::Bind(place, _) | Self::Unset(place) => vec![place],
            Self::Late(late) => late.places(),
            Self::Unknown { reach: Reach::Places(_, places), .. } => places.iter().collect(),
            Self::Compute(..) | Self::New(_) | Self::Call(..) | Self::Unknown { .. } => vec![],
        }
    }

    pub fn operands(&self) -> Vec<&Operand> {
        let mut operands: Vec<_> = self.places().into_iter().flat_map(Place::operands).collect();
        match self {
            Self::Load(..) | Self::Refer(_) | Self::Unset(_) | Self::Unknown { reach: Reach::Nothing | Reach::Frame, .. } => {}
            Self::Store(_, value) | Self::Bind(_, value) => operands.push(value),
            Self::Compute(_, values) | Self::Unknown { reach: Reach::Values(values) | Reach::Places(values, _), .. } => operands.extend(values),
            Self::New(creation) => operands.extend(creation.operands()),
            Self::Call(target, arguments) => {
                operands.push(target);
                operands.extend(arguments.iter().map(Argument::operand));
            }
            Self::Late(late) => operands.extend(late.operands()),
        }

        operands
    }
}

impl End {
    pub fn operands(&self) -> Vec<&Operand> {
        match self {
            Self::Jump(_) => vec![],
            Self::Branch { condition: value, .. } | Self::Return(value) | Self::Throw(value) | Self::Exit(value) => vec![value],
            Self::Suspend { value, key, .. } => std::iter::once(value).chain(key).collect(),
        }
    }

    pub fn successors(&self) -> Vec<BlockId> {
        match self {
            Self::Jump(next) | Self::Suspend { next, .. } => vec![*next],
            Self::Branch { then, otherwise, .. } => vec![*then, *otherwise],
            Self::Return(_) | Self::Throw(_) | Self::Exit(_) => vec![],
        }
    }

    pub fn written(&self) -> Option<Register> {
        match self {
            Self::Suspend { into, .. } => Some(*into),
            Self::Jump(_) | Self::Branch { .. } | Self::Return(_) | Self::Throw(_) | Self::Exit(_) => None,
        }
    }
}
