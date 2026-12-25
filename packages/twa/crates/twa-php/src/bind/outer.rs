use super::Bind;
use crate::late::{Base, LatePlace, Routine};
use std::collections::BTreeSet;
use twa_ir::graph::{Constant, FunctionId, Name, Operand, Slot};

const THIS: &str = "this";

#[derive(Default)]
pub(super) struct Shared {
    names: BTreeSet<Name>,
    is_open: bool,
}

impl Shared {
    fn add(&mut self, routine: &Routine) {
        for place in routine.blocks.iter().flat_map(|block| &block.steps).flat_map(|step| step.instruction.places()) {
            match &place.base {
                Base::Late(LatePlace::Global(Operand::Constant(Constant::Text(name)))) => {
                    self.names.insert(String::from_utf8_lossy(name).into());
                }
                Base::Late(LatePlace::Global(_) | LatePlace::Globals) => self.is_open = true,
                Base::Late(LatePlace::NamedSlot(_) | LatePlace::Permanent(_) | LatePlace::ClassField { .. })
                | Base::Slot(_)
                | Base::Global(_)
                | Base::Value(_) => {}
            }
        }
    }
}

impl Bind<'_> {
    pub(super) fn shared_name(&self, function: FunctionId, slot: Slot) -> Option<Name> {
        if self.made.get(function).is_some() {
            return None;
        }
        let source = self.index.routine(function);
        let name = source.routine.slots[slot].clone();
        self.index.file(&source.signature.path).ok().filter(|unit| unit.main == function && &*name != THIS)?;
        let mut all = self.shared.borrow_mut();
        let shared = all.entry(function).or_insert_with(|| {
            let mut shared = Shared::default();
            let is_own = |own: &std::rc::Rc<crate::source::Function>| own.signature.path == source.signature.path;
            self.index.routines().into_iter().filter(is_own).for_each(|own| shared.add(&own.routine));

            shared
        });

        (shared.is_open || shared.names.contains(&name)).then_some(name)
    }
}
