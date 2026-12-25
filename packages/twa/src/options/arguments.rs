use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Arguments {
    List(Vec<Value>),
    Named(IndexMap<String, Vec<Value>>),
}

impl Arguments {
    pub fn tuples(&self) -> Vec<(Option<&str>, &[Value])> {
        match self {
            Self::List(arguments) => vec![(None, arguments)],
            Self::Named(tuples) => tuples.iter().map(|(name, arguments)| (Some(name.as_str()), arguments.as_slice())).collect(),
        }
    }
}
