use std::collections::HashSet;
use twa_ir::engine::ContextId;
use twa_ir::value::{Content, Kinds, Shape, Value};
use twa_ir::values::State;

#[derive(Clone, Debug, Default)]
pub struct Counts {
    pub known: usize,
    pub typed: usize,
    pub nothing: usize,
    seen: HashSet<(ContextId, usize)>,
}

impl Counts {
    pub fn add(&mut self, context: ContextId, state: &State) {
        for (register, value) in state.registers() {
            if !self.seen.insert((context, register)) {
                continue;
            }
            match () {
                () if is_known(&value.content) => self.known += 1,
                () if value.content.kinds() == Kinds::ALL => self.nothing += 1,
                () => self.typed += 1,
            }
        }
    }
}

fn is_known(content: &Content) -> bool {
    let is_whole = |shape: &Shape| shape.rest().is_none() && shape.values().all(|value: &Value| is_known(&value.content));

    match content.array() {
        Some(shape) => content.atoms().is_empty() && !content.is_open() && is_whole(shape),
        None => content.single().is_some(),
    }
}
