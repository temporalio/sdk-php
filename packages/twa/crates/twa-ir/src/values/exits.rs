use super::language::Language;
use super::run::Engine;
use crate::engine::ContextId;
use crate::graph::{Key, Site};
use crate::value::Value;

#[derive(Clone, Debug)]
pub struct Exits {
    pub returned: Option<Value>,
    pub raised: Option<Value>,
    pub places: Vec<(Site, Option<Key>)>,
    pub reaches_outside: bool,
    pub is_outside: bool,
}

impl<L: Language> Engine<'_, L> {
    pub fn exits(&self, context: ContextId) -> Exits {
        let context = self.values().contexts.get(context);

        Exits {
            returned: context.returned.clone(),
            raised: context.raised.clone(),
            places: context.writes.places.iter().cloned().collect(),
            reaches_outside: context.writes.reaches_outside,
            is_outside: context.is_outside,
        }
    }

    pub fn is_escaped(&self, site: Site) -> bool {
        self.values().heap.is_escaped(site)
    }

    pub fn outside_places(&self) -> Vec<(Site, Option<Key>)> {
        self.values().outside.places.iter().cloned().collect()
    }
}
