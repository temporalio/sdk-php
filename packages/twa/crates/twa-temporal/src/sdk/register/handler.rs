#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessageKind {
    Query,
    Signal,
    Update,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handler {
    pub kind: MessageKind,
    pub name: Option<usize>,
    pub closure: usize,
    pub validator: Option<usize>,
}

impl Handler {
    pub(super) const fn named(kind: MessageKind, validator: Option<usize>) -> Option<Self> {
        Some(Self { kind, name: Some(0), closure: 1, validator })
    }

    pub(super) const fn dynamic(kind: MessageKind, validator: Option<usize>) -> Option<Self> {
        Some(Self { kind, name: None, closure: 0, validator })
    }
}
