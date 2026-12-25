use super::list::List;
use super::{Atom, Content, Kinds};

impl Content {
    pub fn keep(&self, mut is_kept: impl FnMut(&Self) -> bool) -> Self {
        let atoms: Vec<Atom> = self.atoms.iter().filter(|atom| is_kept(&Self::atom((*atom).clone()))).cloned().collect();
        let mut kinds = Kinds::NONE;
        for kind in Kinds::EACH {
            if self.kinds.has(kind) && is_kept(&Self::any_of(kind)) {
                kinds |= kind;
            }
        }
        let classes: Vec<_> = self.classes.iter().filter(|class| is_kept(&Self::instance((*class).clone()))).cloned().collect();
        let shape = self.shape.clone().filter(|shape| is_kept(&Self { shape: Some(shape.clone()), ..Self::default() }));

        Self {
            atoms: if atoms.len() == self.atoms.len() { self.atoms.clone() } else { atoms.into() },
            kinds,
            start: if kinds.has(Kinds::TEXT) { self.start.clone() } else { List::default() },
            classes: classes.into(),
            is_over_limit: self.is_over_limit,
            shape,
        }
    }
}
