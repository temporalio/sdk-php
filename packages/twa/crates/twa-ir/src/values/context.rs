use super::writes::Writes;
use crate::engine::ContextId;
use crate::graph::{FunctionId, Name};
use crate::hash::Map;
use crate::value::{Atom, Value};

const LIMIT: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ContextKey {
    pub function: FunctionId,
    pub class: Option<Name>,
    pub given: Vec<(usize, Vec<Atom>)>,
    pub apart: Option<FunctionId>,
}

#[derive(Debug)]
pub(super) struct Context {
    pub(super) key: ContextKey,
    pub(super) inputs: Vec<Value>,
    pub(super) returned: Option<Value>,
    pub(super) raised: Option<Value>,
    pub(super) writes: Writes,
    pub(super) is_outside: bool,
    pub(super) is_started: bool,
}

#[derive(Debug, Default)]
pub struct Contexts {
    pub(super) all: Vec<Context>,
    ids: Map<ContextKey, ContextId>,
    counts: Map<FunctionId, usize>,
}

impl Contexts {
    pub(super) fn id(&mut self, key: ContextKey, inputs: usize) -> ContextId {
        if let Some(id) = self.ids.get(&key) {
            return *id;
        }
        let count = self.counts.entry(key.function).or_default();
        if *count >= LIMIT && !key.given.is_empty() {
            return self.id(ContextKey { given: vec![], ..key }, inputs);
        }
        *count += 1;
        let id = ContextId(u32::try_from(self.all.len()).expect("fewer than 2^32 contexts"));
        self.ids.insert(key.clone(), id);
        self.all.push(Context {
            key,
            inputs: vec![Value::default(); inputs],
            returned: None,
            raised: None,
            writes: Writes::default(),
            is_outside: false,
            is_started: false,
        });

        id
    }

    pub fn key(&self, context: ContextId) -> &ContextKey {
        &self.all[context.0 as usize].key
    }

    pub(super) fn get(&self, context: ContextId) -> &Context {
        &self.all[context.0 as usize]
    }

    pub(super) fn get_mut(&mut self, context: ContextId) -> &mut Context {
        &mut self.all[context.0 as usize]
    }

    pub(super) fn count(&self) -> usize {
        self.all.len()
    }
}
