use super::Result;
use crate::engine::frame::{Frame, Held};
use crate::engine::{Engine, Outcome};
use twa_php::bind::Global;
use twa_php::late::{Base, Instruction, Place, Step};

impl Engine<'_> {
    pub fn global_step(&mut self, frame: &mut Frame, step: &Step, place: &Place) -> Outcome<Held> {
        let Base::Global(name) = &place.base else { return self.run_step(frame, step) };
        match (Global::of(name), &step.instruction) {
            (Some(Global::Constant(name)), Instruction::Load(..)) => match self.checked_constant(&name)? {
                Some(value) => Ok(Held::Value(value)),
                None => {
                    self.find("Constant", Result::Hole, step.line, "a constant that is not defined at this time");

                    self.constant(&[name]).map(Held::Value)
                }
            },
            (Some(Global::Constant(_) | Global::File(_)), _) => Err(self.unknown("Compute", "a place of the graph")),
            _ => self.run_step(frame, step),
        }
    }
}
