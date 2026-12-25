use super::FunctionId;

pub type Reason = &'static str;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParameterId {
    pub function: FunctionId,
    pub position: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Target {
    pub functions: Vec<FunctionId>,
    pub parameters: Vec<ParameterId>,
    pub unknown: Option<Reason>,
    pub nothing: bool,
}

impl Target {
    pub fn nothing() -> Self {
        Self {
            nothing: true,
            ..Self::default()
        }
    }

    pub fn function(function: FunctionId) -> Self {
        Self::functions(vec![function])
    }

    pub fn functions(functions: Vec<FunctionId>) -> Self {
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
        self.parameters.sort_unstable();
        self.parameters.dedup();
        self.unknown = self.unknown.or(other.unknown);
        self.nothing |= other.nothing;
        self
    }

    pub fn is_empty(&self) -> bool {
        self.functions.is_empty() && self.parameters.is_empty() && self.unknown.is_none()
    }
}
