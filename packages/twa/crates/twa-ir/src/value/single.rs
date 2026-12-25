use super::{Atom, Content, NameId, Origins, Source};
use crate::graph::{Constant, FunctionId};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Value {
    pub content: Content,
    pub name: Option<NameId>,
    pub origins: Origins,
}

impl Value {
    pub fn new(content: Content) -> Self {
        Self { content, ..Self::default() }
    }

    pub fn constant(constant: Constant) -> Self {
        Self::new(Content::constant(constant))
    }

    pub fn function(function: FunctionId) -> Self {
        Self::new(Content::function(function))
    }

    pub fn unknown(content: Content, source: Source) -> Self {
        Self { origins: source.into(), ..Self::new(content) }
    }

    pub fn unnamed(self) -> Self {
        Self { name: None, ..self }
    }

    pub fn join(&mut self, other: &Self, lost: &mut Vec<Atom>) -> bool {
        let has_other_name = self.name.is_some() && self.name != other.name;
        if has_other_name {
            self.name = None;
        }

        self.content.join(&other.content, lost) | self.origins.join(&other.origins) | has_other_name
    }
}
