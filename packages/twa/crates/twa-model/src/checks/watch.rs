use twa_ir::graph::{Nothing, Routine};

pub type Ghost = (&'static str, &'static str);

#[derive(Clone, Copy, Debug)]
pub struct Watch {
    pub ghost: Ghost,
    pub routine: &'static str,
    pub slot: &'static str,
    pub value: &'static str,
}

impl Watch {
    pub fn slot_of(&self, routine: &Routine<Nothing>) -> Option<usize> {
        if !routine.name.starts_with(self.routine) {
            return None;
        }

        routine.slots.iter().position(|slot| **slot == *self.slot)
    }
}
