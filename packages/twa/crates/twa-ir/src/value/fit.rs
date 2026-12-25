use super::{Atom, Classes, Content, Kinds};
use crate::graph::Constant;

pub struct Fit {
    pub content: Content,
    pub can_fail: bool,
}

impl Content {
    pub fn fit<C: Classes + ?Sized>(&self, wanted: &Self, classes: &C) -> Fit {
        let other = self.keep(|part| !part.is_inside(wanted, classes));
        if other.is_nothing() {
            return Fit { content: self.clone(), can_fail: false };
        }
        let mut content = self.meet(wanted, classes);
        content.is_over_limit = self.is_over_limit;
        if !wanted.classes.is_empty() {
            content.join(&other.keep(|part| part.has_objects() && !part.atoms.is_empty()), &mut vec![]);
        }
        content.join(&other.converted(wanted), &mut vec![]);
        let can_grow = |part: &Self| wanted.kinds.has(Kinds::FLOAT) && part.is_integer();

        Fit { content, can_fail: !other.keep(|part| !can_grow(part)).is_nothing() }
    }

    fn is_inside<C: Classes + ?Sized>(&self, wanted: &Self, classes: &C) -> bool {
        let has_class = |class: &str| wanted.kinds.has(Kinds::OBJECT) || wanted.classes.iter().any(|wide| classes.is_a(class, wide));

        self.atoms.iter().all(|atom| wanted.covers(atom, classes))
            && (self.kinds & !wanted.kinds).is_empty()
            && self.classes.iter().all(|class| has_class(class))
            && (self.shape.is_none() || wanted.shape.is_some() || wanted.kinds.has(Kinds::ARRAY))
    }

    fn converted(&self, wanted: &Self) -> Self {
        let mut converted = Self::default();
        if !self.keep(Self::is_scalar).is_nothing() {
            converted = wanted.keep(Self::is_scalar);
        }
        if self.has_objects() && wanted.kinds.has(Kinds::TEXT) {
            converted.kinds |= Kinds::TEXT;
        }

        converted
    }

    fn is_scalar(&self) -> bool {
        let is_scalar = |atom: &Atom| matches!(atom, Atom::Constant(constant) if !matches!(constant, Constant::Null | Constant::Absent));

        self.classes.is_empty()
            && self.shape.is_none()
            && (self.kinds & !(Kinds::INT | Kinds::FLOAT | Kinds::TEXT)).is_empty()
            && self.atoms.iter().all(is_scalar)
    }

    fn is_integer(&self) -> bool {
        self.is_scalar() && (self.kinds & !Kinds::INT).is_empty() && self.atoms.iter().all(|atom| atom.kind() == Kinds::INT)
    }
}
