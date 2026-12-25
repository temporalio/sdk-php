use std::collections::BTreeMap;
use twa_ir::graph::{Constant, FunctionId, Key, Name, Site};
use twa_ir::value::{Atom, Classes, Content, Kinds, Value};
use twa_ir::values::OUTSIDE;

#[derive(Clone, Debug, PartialEq)]
pub enum Real {
    Constant(Constant),
    Array(BTreeMap<Key, Real>, i64),
    Object(usize),
    Cell(usize),
    Function(FunctionId),
    Closure(usize, FunctionId),
    Method(usize, FunctionId),
    Coroutine(usize),
}

#[derive(Clone, Debug)]
pub struct Thing {
    pub site: Option<Site>,
    pub is_outside: bool,
    pub class: Name,
    pub fields: BTreeMap<Key, Real>,
}

pub const MARK: &str = "mark";
pub const ABSENT: Real = Real::Constant(Constant::Absent);

impl Real {
    pub fn bool(value: bool) -> Self {
        Self::Constant(Constant::Bool(value))
    }

    pub fn is_mark(&self) -> bool {
        matches!(self, Self::Constant(Constant::Text(text)) if **text == *MARK.as_bytes())
    }

    pub fn size(&self) -> usize {
        match self {
            Self::Array(items, _) => 1 + items.values().map(Self::size).sum::<usize>(),
            _ => 1,
        }
    }

    pub fn thing(&self) -> Option<usize> {
        match self {
            Self::Object(id) | Self::Cell(id) | Self::Closure(id, _) | Self::Method(id, _) | Self::Coroutine(id) => Some(*id),
            Self::Constant(_) | Self::Array(..) | Self::Function(_) => None,
        }
    }

    pub fn is_inside(&self, value: &Value, things: &[Thing], classes: &dyn Classes) -> bool {
        self.is_in(&value.content, things, classes)
    }

    pub fn is_in(&self, content: &Content, things: &[Thing], classes: &dyn Classes) -> bool {
        let site = |id: usize| things[id].site;
        match self {
            Self::Constant(constant) => content.has(constant),
            Self::Array(items, _) => content.kinds().has(Kinds::ARRAY) || Self::is_array_in(items, content, things, classes),
            Self::Function(function) => content.covers(&Atom::Function(*function), classes),
            Self::Closure(id, function) => content.covers(&Atom::Closure(site(*id).unwrap_or(OUTSIDE), *function), classes),
            Self::Method(id, function) => content.covers(&Atom::Method(site(*id).unwrap_or(OUTSIDE), *function), classes),
            Self::Coroutine(id) => content.covers(&Atom::Coroutine(site(*id).unwrap_or(OUTSIDE)), classes),
            Self::Cell(id) => {
                let is_shared = things[*id].is_outside && content.covers(&Atom::Cell(OUTSIDE), classes);
                let is_global = |atom: &Atom| matches!(atom, Atom::Cell(site) if site.function == OUTSIDE.function);

                is_shared || site(*id).map_or_else(|| content.atoms().iter().any(is_global), |site| content.covers(&Atom::Cell(site), classes))
            }
            Self::Object(id) => match site(*id) {
                Some(site) => content.covers(&Atom::Object(site, things[*id].class.clone()), classes),
                None => content.kinds().has(Kinds::OBJECT) || content.classes().contains(&things[*id].class),
            },
        }
    }

    fn is_array_in(items: &BTreeMap<Key, Self>, content: &Content, things: &[Thing], classes: &dyn Classes) -> bool {
        let Some(shape) = content.array() else { return false };
        let is_in = |key: &Key, item: &Self| item.is_inside(&shape.get(Some(key), &mut vec![]), things, classes);

        items.iter().all(|(key, item)| is_in(key, item)) && shape.items().all(|(key, _)| items.contains_key(key) || is_in(key, &ABSENT))
    }
}
