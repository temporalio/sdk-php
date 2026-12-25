use super::Kinds;
use crate::graph::{Constant, FunctionId, Name, Site};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Atom {
    Constant(Constant),
    Function(FunctionId),
    Closure(Site, FunctionId),
    Method(Site, FunctionId),
    Object(Site, Name),
    Coroutine(Site),
    Cell(Site),
}

impl Atom {
    pub fn kind(&self) -> Kinds {
        match self {
            Self::Constant(Constant::Int(_)) => Kinds::INT,
            Self::Constant(Constant::Float(_)) => Kinds::FLOAT,
            Self::Constant(Constant::Text(_)) => Kinds::TEXT,
            Self::Constant(Constant::Absent | Constant::Null | Constant::Bool(_)) | Self::Cell(_) => Kinds::NONE,
            Self::Function(_) | Self::Closure(..) | Self::Method(..) => Kinds::FUNCTION,
            Self::Object(..) | Self::Coroutine(_) => Kinds::OBJECT,
        }
    }

    pub fn is_constant(&self) -> bool {
        matches!(self, Self::Constant(_))
    }

    pub fn is_callable(&self) -> bool {
        matches!(self, Self::Function(_) | Self::Closure(..) | Self::Method(..) | Self::Coroutine(_))
    }

    pub fn place(&self) -> Option<Site> {
        match self {
            Self::Object(site, _) | Self::Cell(site) => Some(*site),
            Self::Constant(_) | Self::Function(_) | Self::Closure(..) | Self::Method(..) | Self::Coroutine(_) => None,
        }
    }
}
