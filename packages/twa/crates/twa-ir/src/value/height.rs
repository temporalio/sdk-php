use super::{Atom, Content, Kinds, Value};

impl Content {
    fn height(&self) -> usize {
        self.array().map_or(0, |shape| 1 + shape.values().map(|value| value.content.height()).max().unwrap_or(0))
    }
}

impl Value {
    pub(super) fn limited(mut self, height: usize, lost: &mut Vec<Atom>) -> Self {
        if self.content.height() <= height {
            return self;
        }
        let Some(shape) = self.content.shape.take() else { return self };
        if height == 0 {
            shape.values().for_each(|value| self.lose(value, lost));
            self.content.kinds |= Kinds::ARRAY;
        } else {
            self.content.shape = Some(shape.limited(height - 1, lost).into());
        }

        self
    }

    pub(super) fn lose(&mut self, value: &Self, lost: &mut Vec<Atom>) {
        lost.extend(value.content.atoms().iter().filter(|atom| !atom.is_constant()).cloned());
        self.origins.join(&value.origins.below());
        if let Some(shape) = value.content.array() {
            shape.values().for_each(|value| self.lose(value, lost));
        }
    }
}
