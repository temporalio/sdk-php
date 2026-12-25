use super::list::List;
use super::{Atom, Kinds, Shape};
use crate::graph::{Constant, FunctionId, Name};
use std::rc::Rc;

pub const LIMIT: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    pub(super) atoms: List<Atom>,
    pub(super) kinds: Kinds,
    pub(super) start: List<u8>,
    pub(super) classes: List<Name>,
    pub(super) shape: Option<Rc<Shape>>,
    pub(super) is_over_limit: bool,
}

impl Content {
    pub fn atom(atom: Atom) -> Self {
        Self { atoms: [atom].into(), ..Self::default() }
    }

    pub fn atoms_of(atoms: impl IntoIterator<Item = Atom>) -> Self {
        let mut atoms: Vec<_> = atoms.into_iter().collect();
        atoms.sort_unstable();
        atoms.dedup();

        Self { atoms: atoms.into(), ..Self::default() }
    }

    pub fn constant(constant: Constant) -> Self {
        Self::atom(Atom::Constant(constant))
    }

    pub fn function(function: FunctionId) -> Self {
        Self::atom(Atom::Function(function))
    }

    pub fn any_of(kinds: Kinds) -> Self {
        Self { kinds, ..Self::default() }
    }

    pub fn instance(class: Name) -> Self {
        Self { classes: [class].into(), ..Self::default() }
    }

    pub fn shape(shape: Shape) -> Self {
        Self { shape: Some(shape.into()), ..Self::default() }
    }

    pub fn bool() -> Self {
        Self::atoms_of([false, true].map(|value| Atom::Constant(Constant::Bool(value))))
    }

    pub fn any() -> Self {
        let simple = [Constant::Null, Constant::Bool(false), Constant::Bool(true)];

        Self { kinds: Kinds::ALL, ..Self::atoms_of(simple.map(Atom::Constant)) }
    }

    pub fn any_or_absent() -> Self {
        let mut content = Self::any();
        content.join(&Self::constant(Constant::Absent), &mut vec![]);

        content
    }

    pub fn is_nothing(&self) -> bool {
        self.atoms.is_empty() && !self.is_open() && self.shape.is_none()
    }

    pub fn is_open(&self) -> bool {
        !self.kinds.is_empty() || !self.classes.is_empty()
    }

    pub fn atoms(&self) -> &[Atom] {
        &self.atoms
    }

    pub fn kinds(&self) -> Kinds {
        self.kinds
    }

    pub fn classes(&self) -> &[Name] {
        &self.classes
    }

    pub fn array(&self) -> Option<&Shape> {
        self.shape.as_deref()
    }

    pub fn constants(&self) -> impl Iterator<Item = &Constant> {
        self.atoms.iter().filter_map(|atom| match atom {
            Atom::Constant(constant) => Some(constant),
            _ => None,
        })
    }

    pub fn single(&self) -> Option<&Atom> {
        match &self.atoms[..] {
            [atom] if !self.is_open() && self.shape.is_none() => Some(atom),
            _ => None,
        }
    }

    pub fn has(&self, constant: &Constant) -> bool {
        let atom = Atom::Constant(constant.clone());

        self.kinds.has(atom.kind()) || self.atoms.binary_search(&atom).is_ok()
    }

    pub fn is_known_callable(&self) -> bool {
        !self.is_open() && self.array().is_none() && self.atoms.iter().all(Atom::is_callable)
    }

    pub fn has_objects(&self) -> bool {
        self.kinds.has(Kinds::OBJECT) || !self.classes.is_empty() || self.atoms.iter().any(|atom| atom.kind().has(Kinds::OBJECT))
    }

    pub fn is_pointer(&self) -> bool {
        (self.kinds & !Kinds::OBJECT).is_empty() && self.shape.is_none() && self.atoms.iter().all(|atom| atom.place().is_some())
    }

    pub fn has_cells(&self) -> bool {
        let has_own = self.atoms.last().is_some_and(|atom| matches!(atom, Atom::Cell(_)));

        has_own || self.array().is_some_and(|shape| shape.values().any(|value| value.content.has_cells()))
    }

    pub fn split(&self, is_first: impl Fn(&Atom) -> bool) -> (Self, Self) {
        if !self.atoms.iter().any(&is_first) {
            return (Self::default(), self.clone());
        }
        let (first, second): (Vec<_>, Vec<_>) = self.atoms.iter().cloned().partition(is_first);

        (Self { atoms: first.into(), ..Self::default() }, Self { atoms: second.into(), ..self.clone() })
    }

    pub fn without_shape(self) -> Self {
        Self { shape: None, ..self }
    }

    pub fn without(&self, constant: &Constant) -> Self {
        self.split(|atom| matches!(atom, Atom::Constant(own) if own == constant)).1
    }

    pub fn join(&mut self, other: &Self, lost: &mut Vec<Atom>) -> bool {
        let before = (self.kinds, self.start.clone(), self.classes.clone(), self.atoms.clone(), self.is_over_limit);
        if !(self.start.is_empty() && other.start.is_empty()) {
            self.start = self.common_start(other);
        }
        self.kinds |= other.kinds;
        self.is_over_limit |= other.is_over_limit;
        self.join_atoms(other, lost);
        self.join_classes(&other.classes);
        let has_new_shape = self.join_shape(other, lost);

        has_new_shape || before != (self.kinds, self.start.clone(), self.classes.clone(), self.atoms.clone(), self.is_over_limit)
    }

    fn join_atoms(&mut self, other: &Self, lost: &mut Vec<Atom>) {
        let is_known = |atom: &Atom| self.atoms.binary_search(atom).is_ok();
        let is_object = |atom: &Atom| matches!(atom, Atom::Object(..));
        let is_kept = |atom: &&Atom| !atom.is_constant() || !self.kinds.has(atom.kind());
        let is_final = |atom: &Atom| is_kept(&atom) && !(self.is_over_limit && is_object(atom));
        if (self.atoms.is_same(&other.atoms) || other.atoms.iter().all(is_known)) && self.atoms.iter().all(is_final) {
            return;
        }
        let new = other.atoms.iter().filter(|atom| !is_known(atom));
        let mut atoms: Vec<_> = self.atoms.iter().chain(new).filter(is_kept).cloned().collect();
        if atoms.iter().filter(|atom| atom.is_constant() && !atom.kind().is_empty()).count() > LIMIT {
            for atom in atoms.extract_if(.., |atom| atom.is_constant() && !atom.kind().is_empty()) {
                self.kinds |= atom.kind();
            }
        }
        self.is_over_limit |= atoms.iter().filter(|atom| is_object(atom)).count() > LIMIT;
        if self.is_over_limit {
            for atom in atoms.extract_if(.., |atom| is_object(atom)) {
                if let Atom::Object(_, class) = &atom {
                    self.join_classes(std::slice::from_ref(class));
                }
                lost.push(atom);
            }
        }
        atoms.sort_unstable();
        self.atoms = atoms.into();
    }

    pub(super) fn join_classes(&mut self, classes: &[Name]) {
        if classes.iter().any(|class| !self.classes.contains(class)) {
            let mut all: Vec<_> = self.classes.iter().chain(classes).cloned().collect();
            all.sort_unstable();
            all.dedup();
            self.classes = all.into();
        }
        if self.classes.len() > LIMIT {
            self.kinds |= Kinds::OBJECT;
        }
        if self.kinds.has(Kinds::OBJECT) && !self.classes.is_empty() {
            self.classes = List::default();
        }
    }

    pub(crate) fn with_shape(self, shape: Shape) -> Self {
        Self { shape: Some(shape.into()), ..self }
    }

    fn join_shape(&mut self, other: &Self, lost: &mut Vec<Atom>) -> bool {
        match (&mut self.shape, &other.shape) {
            (_, None) => false,
            (Some(own), Some(new)) if Rc::ptr_eq(own, new) => false,
            (Some(own), Some(new)) => Rc::make_mut(own).join(new, lost),
            (None, Some(new)) => {
                self.shape = Some(new.clone());

                true
            }
        }
    }
}
