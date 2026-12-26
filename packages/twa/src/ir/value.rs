use crate::graph::Reason;
use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Value {
    pub functions: Vec<u32>,
    pub parameters: Vec<(u32, u32)>,
    pub results: Vec<(u32, u32)>,
    pub unknown: Option<Unknown>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unknown {
    Value,
    Field,
    Result,
    Element,
    Channel,
}

impl Unknown {
    pub fn reason(self) -> Reason {
        match self {
            Self::Value => "the called value is not known",
            Self::Field => "the function comes from a field",
            Self::Result => "the function is the result of a call",
            Self::Element => "the function comes from a list or a map",
            Self::Channel => "the function comes from a channel",
        }
    }
}

impl Value {
    pub fn named(&self) -> impl Iterator<Item = u32> {
        let positions = self.parameters.iter().chain(&self.results);
        let functions = self.functions.iter().copied();
        functions.chain(positions.map(|(function, _)| *function))
    }
}
