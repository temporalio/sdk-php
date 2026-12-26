use crate::graph::FunctionId;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Name {
    Local(String),
    Field(String),
    Static { class: String, name: String },
    Made(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Call(u32),
    Yield(u32),
    Name(Name),
    Item(Box<Value>),
    List(Vec<Element>),
    Function(Vec<FunctionId>),
    Plain,
    NotKnown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Element {
    One(Value),
    Each(Value),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Argument {
    pub position: u32,
    pub value: Element,
}

impl Value {
    pub fn item(self) -> Self {
        match self {
            Self::Plain | Self::NotKnown => self,
            value => Self::Item(Box::new(value)),
        }
    }

    pub fn root(&self) -> Option<&Name> {
        match self {
            Self::Name(name) => Some(name),
            Self::Item(value) => value.root(),
            _ => None,
        }
    }
}
