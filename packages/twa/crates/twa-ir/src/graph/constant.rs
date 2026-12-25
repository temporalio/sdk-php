use std::rc::Rc;

pub type Name = Rc<str>;

#[derive(Clone, Copy, Debug)]
pub struct Float(pub f64);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Constant {
    Absent,
    Null,
    Bool(bool),
    Int(i64),
    Float(Float),
    Text(Rc<[u8]>),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    Content,
    Int(i64),
    Text(Rc<[u8]>),
}

impl Float {
    fn order(self) -> i64 {
        let bits = self.0.to_bits().cast_signed();

        bits ^ ((bits >> 63).cast_unsigned() >> 1).cast_signed()
    }
}

impl PartialEq for Float {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for Float {}

impl PartialOrd for Float {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Float {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.order().cmp(&other.order())
    }
}

impl std::hash::Hash for Float {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

impl Constant {
    pub fn text(text: &str) -> Self {
        Self::Text(text.as_bytes().into())
    }
}

impl Key {
    pub fn text(text: &str) -> Self {
        Self::Text(text.as_bytes().into())
    }
}
