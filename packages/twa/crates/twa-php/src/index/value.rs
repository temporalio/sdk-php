use super::missing::Missing;
use crate::language::constants;
use indexmap::IndexMap;
use twa_ir::graph::{Constant, FunctionId, Key, Name};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Constant(Constant),
    Array(IndexMap<Key, Value>),
    Case { class: Name, name: Name },
    Object { class: Name, arguments: Vec<(Option<Name>, Value)> },
    Closure(FunctionId),
    GlobalConstant(Vec<Name>),
    Missing(Missing),
    Unknown(Name),
}

impl Value {
    pub fn text(text: &str) -> Self {
        Self::Constant(Constant::text(text))
    }

    pub fn unknown(reason: impl AsRef<str>) -> Self {
        Self::Unknown(reason.as_ref().into())
    }

    pub fn obstacle(&self) -> Option<Self> {
        match self {
            Self::Missing(_) | Self::Unknown(_) => Some(self.clone()),
            Self::GlobalConstant(names) => Some(Self::unknown(format!("the constant {}", names[0]))),
            Self::Constant(_) | Self::Array(_) | Self::Case { .. } | Self::Object { .. } | Self::Closure(_) => None,
        }
    }

    pub fn is_open(&self) -> bool {
        match self {
            Self::Array(items) => items.values().any(Self::is_open),
            Self::Object { .. } => true,
            Self::GlobalConstant(names) => !names.iter().any(|name| constants().contains_key(&**name)),
            value => value.obstacle().is_some(),
        }
    }

    pub fn truth(&self) -> Option<bool> {
        match self {
            Self::Constant(constant) => Some(match constant {
                Constant::Absent | Constant::Null | Constant::Bool(false) | Constant::Int(0) => false,
                Constant::Float(float) => float.0 != 0.0,
                Constant::Text(text) => !matches!(&**text, b"" | b"0"),
                Constant::Bool(true) | Constant::Int(_) => true,
            }),
            Self::Array(items) => Some(!items.is_empty()),
            Self::Case { .. } | Self::Object { .. } | Self::Closure(_) => Some(true),
            Self::GlobalConstant(_) | Self::Missing(_) | Self::Unknown(_) => None,
        }
    }
}
