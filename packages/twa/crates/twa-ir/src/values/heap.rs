use super::guard::Guard;
use crate::engine::ContextId;
use crate::graph::{Constant, FunctionId, Key, Name, Site};
use crate::hash::Map;
use crate::value::{Atom, Content, Origins, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const OUTSIDE: Site = Site { function: FunctionId(u32::MAX), block: u32::MAX, step: u32::MAX, part: u32::MAX };

#[derive(Debug, Default)]
pub(super) struct Object {
    pub(super) class: Option<Name>,
    pub(super) fields: BTreeMap<Key, Value>,
    pub(super) rest: Option<Value>,
    pub(super) filled: BTreeSet<Key>,
    pub(super) guards: BTreeSet<Guard>,
    pub(super) is_escaped: bool,
    pub(super) is_created: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Later {
    pub(super) value: Value,
    pub(super) raised: Option<Value>,
}

#[derive(Debug)]
pub(super) struct Heap {
    pub(super) objects: Map<Site, Object>,
    pub(super) wild: Value,
    is_wide: bool,
    pub(super) later: Map<Site, Later>,
    pub(super) coroutines: Map<Site, BTreeSet<ContextId>>,
}

impl Heap {
    pub(super) fn new(is_wide: bool, has_references: bool) -> Self {
        let outside = Object {
            fields: [(Key::Content, Value::default())].into(),
            guards: [Guard::Outside].into(),
            is_escaped: true,
            is_created: true,
            ..Object::default()
        };

        let mut heap =
            Self { objects: Map::from_iter([(OUTSIDE, outside)]), wild: Value::default(), is_wide, later: Map::default(), coroutines: Map::default() };
        if has_references {
            heap.add_wild_cells(Origins::default());
        }

        heap
    }

    pub(super) fn is_escaped(&self, site: Site) -> bool {
        self.objects.get(&site).is_some_and(|object| object.is_escaped)
    }

    pub(super) fn load(&self, site: Site, key: Option<&Key>, outside: impl Fn(&Object, &Content) -> Content, lost: &mut Vec<Atom>) -> Value {
        let Some(object) = self.objects.get(&site).filter(|object| object.is_created) else { return Value::default() };
        let own = key.and_then(|key| object.fields.get(key));
        let mut found = own.cloned().unwrap_or_else(|| Value::constant(Constant::Absent));
        for value in object.fields.values().filter(|_| key.is_none()).chain(&object.rest) {
            found.join(value, lost);
        }
        if object.is_escaped {
            let wild = if key == Some(&Key::Content) { &Content::default() } else { &self.wild.content };
            found.join(&Value { content: outside(object, wild), ..self.wild.clone() }, lost);
        }

        found.unnamed()
    }

    pub(super) fn add_wild_cells(&mut self, origins: Origins) -> bool {
        self.wild.join(&Value { origins, ..Value::new(Content::atom(Atom::Cell(OUTSIDE))) }, &mut vec![])
    }

    pub(super) fn create(&mut self, site: Site, class: Option<Name>, fields: impl IntoIterator<Item = Key>) -> bool {
        let object = self.objects.entry(site).or_default();
        let is_new = !std::mem::replace(&mut object.is_created, true);
        if is_new {
            object.class = class;
        }
        for key in fields {
            object.fields.entry(key).or_default();
        }

        is_new
    }

    pub(super) fn fill(&mut self, site: Site, key: Key) {
        self.objects.entry(site).or_default().filled.insert(key);
    }

    pub(super) fn store(&mut self, site: Site, key: Option<&Key>, value: Value, lost: &mut Vec<Atom>) -> bool {
        if site == OUTSIDE {
            return false;
        }
        let Some(object) = self.objects.get_mut(&site).filter(|object| object.is_created) else { return false };
        match key {
            Some(key) => match object.fields.get_mut(key) {
                Some(own) => own.widen(&value, self.is_wide, lost),
                None => {
                    let mut first = Value::constant(Constant::Absent);
                    first.join(&value, lost);
                    object.fields.insert(key.clone(), first);

                    true
                }
            },
            None => object.rest.get_or_insert_default().widen(&value, self.is_wide, lost),
        }
    }
}
