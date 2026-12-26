use super::frame::FrameId;
use crate::flow::Name;
use crate::graph::{FunctionId, Reason};
use crate::model::tree::{OperationId, ScopeId};
use std::collections::BTreeSet;
use std::fmt::{self, Display, Formatter};

pub type Links = BTreeSet<Link>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Link {
    Plain,
    Operation(OperationId),
    Scope(ScopeId),
    Condition(usize),
    Group(usize),
    Generator(FrameId),
    Function(FunctionId, FrameId),
    Stub(Stub, usize),
    Object(usize),
    Saga(usize),
    Mutex(usize),
    NotKnown(Reason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stub {
    Activity,
    ChildWorkflow,
    ExternalWorkflow,
    ContinueAsNew,
    Nexus,
}

impl Link {
    pub fn is_a_promise(self) -> bool {
        matches!(
            self,
            Self::Operation(_) | Self::Scope(_) | Self::Condition(_) | Self::Group(_)
        )
    }

    pub fn is_kept_by_a_list(self) -> bool {
        !matches!(self, Self::Plain | Self::Object(_) | Self::NotKnown(_))
    }
}

pub fn plain() -> Links {
    Links::from([Link::Plain])
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Variable {
    Local(FrameId, String),
    Made(FrameId, u32),
    Field(usize, String),
    Static(String, String),
    Call(FrameId, u32),
    Yield(FrameId, u32),
    Returned(FrameId),
    Scope(ScopeId),
    Compensations(usize),
}

impl Variable {
    pub fn of(name: &Name, frame: FrameId, object: usize) -> Self {
        match name {
            Name::Local(name) => Self::Local(frame, name.clone()),
            Name::Made(number) => Self::Made(frame, *number),
            Name::Field(name) => Self::Field(object, name.clone()),
            Name::Static { class, name } => Self::Static(class.clone(), name.clone()),
        }
    }

    pub fn is_seen_by_others(&self) -> bool {
        matches!(self, Self::Field(..) | Self::Static(..))
    }
}

impl Display for Variable {
    fn fmt(&self, text: &mut Formatter) -> fmt::Result {
        match self {
            Self::Local(frame, name) => write!(text, "{}.{name}", frame.0),
            Self::Made(frame, number) => write!(text, "{}.%{number}", frame.0),
            Self::Field(object, name) => write!(text, "object {object}.{name}"),
            Self::Static(class, name) => write!(text, "{class}::{name}"),
            Self::Call(frame, number) => write!(text, "call {}.{number}", frame.0),
            Self::Yield(frame, number) => write!(text, "yield {}.{number}", frame.0),
            Self::Returned(frame) => write!(text, "result of {}", frame.0),
            Self::Scope(scope) => write!(text, "scope {}", scope.0),
            Self::Compensations(saga) => write!(text, "saga {saga}"),
        }
    }
}
