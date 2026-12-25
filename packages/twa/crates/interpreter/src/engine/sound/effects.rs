use super::cover::is_cell;
use super::print::{Print, fields};
use super::real::Real;
use super::watch::title;
use crate::engine::bound::graph::Place;
use crate::engine::frame::{Frame, Held};
use crate::engine::object::Object;
use crate::engine::{Engine, Outcome};
use crate::host::Stop;
use crate::value::{Key, Value};
use std::rc::Rc;
use twa_ir::effect::{Effect, Outcome as Result, Throws, Writes};
use twa_ir::graph::{Operand, Row};
use twa_php::language::Operator;

const DEPTH: usize = 3;

pub type Fields = Vec<(Key, Print)>;
pub type Copy = Vec<(Object, Fields)>;

impl Engine<'_> {
    pub fn compute_watched(&mut self, frame: &mut Frame, row: &Rc<Row>, operands: &[Operand], at: Option<(Place, usize)>) -> Outcome<Held> {
        let effect = at
            .and_then(|at| self.bound.graph.as_ref()?.facts.effects.get(&at).cloned())
            .filter(|_| self.is_watched() && !is_argument(row) && !self.has_error_handler());
        let Some(effect) = effect else { return self.compute_known(frame, row, operands) };
        let before = match effect.writes {
            Writes::Nothing if !effect.calls => self.reached(frame, operands),
            Writes::First if !effect.calls => self.reached(frame, &operands[1..]),
            _ => vec![],
        };
        let result = self.compute_known(frame, row, operands);
        if let Some((claim, detail)) = self.wrong_effect(&effect, &result, &before) {
            let line = frame.activation.line.get();
            self.violate(claim, line, format!("{} in {}", row.name, title(frame, frame.step)), detail);
        }

        result
    }

    fn wrong_effect(&self, effect: &Effect, result: &Outcome<Held>, before: &Copy) -> Option<(&'static str, String)> {
        let graph = self.bound.graph.as_ref()?;
        let cover = self.cover(graph);
        if let Some((object, _)) = before.iter().find(|(object, own)| fields(object) != *own) {
            return Some(("the writes of a row", format!("{object:?} is different after it")));
        }
        match result {
            Err(Stop::Thrown(error)) => match &effect.throws {
                Throws::Any => None,
                throws => {
                    let content = throws.content().unwrap_or_default();

                    cover.inside("the exceptions of a row", "it", &content, &Real::Value(error.clone())).err()
                }
            },
            Ok(_) if !effect.returns => Some(("the end of a row", "it returns".into())),
            Ok(held) => match (&effect.result, Real::of_register(held)) {
                (Result::Value(content), Some(real)) if !is_cell(content) => cover.inside("the result of a row", "it", content, &real.plain()).err(),
                _ => None,
            },
            Err(_) => None,
        }
    }

    fn reached(&self, frame: &Frame, operands: &[Operand]) -> Copy {
        let mut copy = vec![];
        for operand in operands {
            let value = match operand {
                Operand::Register(register) => Real::of_register(&frame.registers[*register]),
                Operand::Slot(slot) => Some(Real::of_slot(frame, *slot)),
                Operand::Constant(_) | Operand::Function(_) => None,
            };
            if let Some(Real::Value(value)) = value.map(Real::plain) {
                reach(&value, DEPTH, &mut copy);
            }
        }

        copy
    }
}

fn is_argument(row: &Row) -> bool {
    matches!(Operator::of(row), Some(Operator::Typed | Operator::Converted))
}

fn reach(value: &Value, depth: usize, copy: &mut Copy) {
    match value {
        Value::Object(object) if depth > 0 && !copy.iter().any(|(own, _)| Rc::ptr_eq(own, object)) => {
            copy.push((object.clone(), fields(object)));
        }
        Value::Array(array) if depth > 0 => array.items.values().take(16).for_each(|slot| reach(&slot.value(), depth - 1, copy)),
        _ => {}
    }
}
