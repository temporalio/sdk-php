use super::interpret::{Interpreter, Run, Stop};
use super::snapshots::Frame;
use super::value::Real;
use twa_ir::graph::{Creation, Key, Passing, Site};

impl Interpreter<'_> {
    pub fn create(&mut self, creation: &Creation, site: Site, frame: &mut Frame) -> Run<Real> {
        match creation {
            Creation::Object { class, fields } => {
                let id = self.thing(Some(site), class);
                for (name, value) in fields {
                    let value = self.read(value, frame)?;
                    self.things[id].fields.insert(Key::text(name), value);
                }

                Ok(Real::Object(id))
            }
            Creation::Closure { function, captures } => {
                let id = self.thing(Some(site), "closure");
                let routine = self.program.routines[function].clone();
                for ((index, value), parameter) in (0..).zip(captures).zip(&routine.captures) {
                    let mut value = self.read(value, frame)?;
                    if parameter.passing == Passing::Value {
                        value = self.dereference(value)?;
                    }
                    self.things[id].fields.insert(Key::Int(index), value);
                }

                Ok(Real::Closure(id, *function))
            }
            Creation::Method { owner, targets } => {
                let owner = self.read(owner, frame)?;
                let Real::Object(object) = owner else { return Err(Stop::End) };
                let Some((_, function)) = targets.iter().find(|(class, _)| *class == self.things[object].class) else { return Err(Stop::End) };
                let id = self.thing(Some(site), "method");
                self.things[id].fields.insert(Key::Int(0), owner);

                Ok(Real::Method(id, *function))
            }
        }
    }
}
