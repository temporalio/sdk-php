use crate::graph::{FunctionId, ParameterId, Reason};
use mago_word::Word;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Callee {
    ForAnyClass(FunctionId),
    ForClass(FunctionId, Word),
    ForClassOfCaller(FunctionId),
    OfCaller(Box<OfCaller>),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct OfCaller {
    pub wanted: Wanted,
    pub for_any_class: Callees,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Wanted {
    pub around: Word,
    pub owner: OwnerOfCaller,
    pub member: Member,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OwnerOfCaller {
    Static,
    UserOfTrait,
    ParentOfUser,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Member {
    Method(Word),
    StaticMethod(Word),
    Constructor,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Callees {
    pub functions: Vec<Callee>,
    pub parameters: Vec<ParameterId>,
    pub unknown: Option<Reason>,
    pub nothing: bool,
}

impl Callee {
    pub fn function(&self) -> Option<FunctionId> {
        match self {
            Self::ForAnyClass(function)
            | Self::ForClass(function, _)
            | Self::ForClassOfCaller(function) => Some(*function),
            Self::OfCaller(of_caller) => of_caller.for_any_class.first(),
        }
    }
}

impl From<Callee> for Callees {
    fn from(callee: Callee) -> Self {
        Self::functions(vec![callee])
    }
}

impl Callees {
    pub fn nothing() -> Self {
        Self {
            nothing: true,
            ..Self::default()
        }
    }

    pub fn functions(functions: Vec<Callee>) -> Self {
        Self {
            functions,
            ..Self::default()
        }
    }

    pub fn parameter(parameter: ParameterId) -> Self {
        Self {
            parameters: vec![parameter],
            ..Self::default()
        }
    }

    pub fn unknown(reason: Reason) -> Self {
        Self {
            unknown: Some(reason),
            ..Self::default()
        }
    }

    pub fn join(mut self, other: Self) -> Self {
        self.functions.extend(other.functions);
        self.functions.sort_unstable();
        self.functions.dedup();
        self.parameters.extend(other.parameters);
        self.unknown = self.unknown.or(other.unknown);
        self.nothing |= other.nothing;
        self
    }

    pub fn is_empty(&self) -> bool {
        self.functions.is_empty() && self.parameters.is_empty() && self.unknown.is_none()
    }

    pub fn is_known(&self) -> bool {
        let is_known = |callee: &Callee| match callee {
            Callee::OfCaller(of_caller) => of_caller.for_any_class.is_known(),
            _ => true,
        };
        self.unknown.is_none() && self.functions.iter().all(is_known)
    }

    pub fn first(&self) -> Option<FunctionId> {
        self.functions.iter().filter_map(Callee::function).min()
    }
}
