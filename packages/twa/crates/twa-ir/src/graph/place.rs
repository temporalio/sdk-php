use super::{LateBase, LateForm, Name, Operand, Slot};

#[derive(Clone, Debug)]
pub enum Base<Late: LateForm> {
    Slot(Slot),
    Global(Name),
    Value(Operand),
    Late(Late::Base),
}

#[derive(Clone, Debug)]
pub enum Link {
    Index(Operand),
    Append,
    Field(Operand),
}

#[derive(Clone, Debug)]
pub struct Place<Late: LateForm> {
    pub base: Base<Late>,
    pub links: Vec<Link>,
}

impl<Late: LateForm> From<Base<Late>> for Place<Late> {
    fn from(base: Base<Late>) -> Self {
        Self { base, links: vec![] }
    }
}

impl<Late: LateForm> Place<Late> {
    pub fn slot(slot: Slot) -> Self {
        Base::Slot(slot).into()
    }

    pub fn value(value: Operand) -> Self {
        Base::Value(value).into()
    }

    pub fn with(mut self, link: Link) -> Self {
        self.links.push(link);

        self
    }

    pub fn operands(&self) -> Vec<&Operand> {
        let mut operands = match &self.base {
            Base::Value(value) => vec![value],
            Base::Late(base) => base.operands(),
            Base::Slot(_) | Base::Global(_) => vec![],
        };
        operands.extend(self.links.iter().filter_map(|link| match link {
            Link::Index(key) | Link::Field(key) => Some(key),
            Link::Append => None,
        }));

        operands
    }
}
