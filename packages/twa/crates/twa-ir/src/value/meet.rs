use super::list::List;
use super::{Atom, Content, Kinds};
use crate::graph::Name;

pub trait Classes {
    fn is_a(&self, class: &str, parent: &str) -> bool;
}

impl Content {
    pub fn meet<C: Classes + ?Sized>(&self, other: &Self, classes: &C) -> Self {
        if self == other {
            return self.clone();
        }
        let own = self.atoms.iter().filter(|atom| other.covers(atom, classes));
        let new = other.atoms.iter().filter(|atom| self.covers(atom, classes) && self.atoms.binary_search(atom).is_err());
        let met = Self::atoms_of(own.chain(new).cloned());
        let shape = match (&self.shape, &other.shape) {
            (Some(shape), _) if other.shape.is_some() || other.kinds.has(Kinds::ARRAY) => Some(shape.clone()),
            (None, Some(shape)) if self.kinds.has(Kinds::ARRAY) => Some(shape.clone()),
            _ => None,
        };
        let mut met = Self { kinds: self.kinds & other.kinds, shape, is_over_limit: self.is_over_limit && other.is_over_limit, ..met };
        met.join_classes(&self.common_classes(other, classes));

        met
    }

    pub fn with_classes<C: Classes + ?Sized>(self, wanted: &[Name], classes: &C) -> Self {
        if wanted.is_empty() {
            return self;
        }
        let common = self.common_classes(&Self { classes: wanted.to_vec().into(), ..Self::default() }, classes);
        let mut known = Self { kinds: self.kinds & !Kinds::OBJECT, classes: List::default(), ..self };
        known.join_classes(&common);

        known
    }

    pub fn covers<C: Classes + ?Sized>(&self, atom: &Atom, classes: &C) -> bool {
        let is_instance = |class: &str| self.classes.iter().any(|own| classes.is_a(class, own));

        self.kinds.has(atom.kind()) || self.atoms.binary_search(atom).is_ok() || matches!(atom, Atom::Object(_, class) if is_instance(class))
    }

    fn common_classes<C: Classes + ?Sized>(&self, other: &Self, classes: &C) -> Vec<Name> {
        if self.kinds.has(Kinds::OBJECT) || other.kinds.has(Kinds::OBJECT) {
            return self.classes.iter().chain(other.classes.iter()).cloned().collect();
        }
        let mut common = vec![];
        for class in self.classes.iter() {
            let below = other.classes.iter().filter(|narrow| classes.is_a(narrow, class)).cloned();
            let is_kept = other.classes.iter().any(|wide| !classes.is_a(wide, class));
            common.extend(below.chain(is_kept.then(|| class.clone())));
        }

        common
    }
}
