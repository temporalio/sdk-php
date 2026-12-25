use super::{Atom, Content, Value};

impl Content {
    pub(crate) fn widen(&mut self, other: &Self, is_wide: bool, lost: &mut Vec<Atom>) -> bool {
        if !is_wide {
            return self.join(other, lost);
        }
        let before = self.clone();
        let mut value = Value::new(std::mem::take(self));
        value.widen(&Value::new(other.clone()), is_wide, lost);
        *self = value.content;

        before != *self
    }
}

impl Value {
    pub(crate) fn widen(&mut self, other: &Self, is_wide: bool, lost: &mut Vec<Atom>) -> bool {
        if !is_wide {
            return self.join(other, lost);
        }
        let before = self.clone();
        self.join(other, lost);
        if !before.content.is_nothing() && before.content != self.content {
            self.open(lost);
        }

        before != *self
    }

    fn open(&mut self, lost: &mut Vec<Atom>) {
        let whole = std::mem::take(&mut self.content);
        let (cells, others) = whole.split(|atom| matches!(atom, Atom::Cell(_)));
        self.lose(&Self { content: others, ..Self::default() }, lost);
        self.content = Content::any_or_absent();
        self.content.join(&cells, lost);
    }
}
