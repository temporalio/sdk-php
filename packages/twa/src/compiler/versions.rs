use super::Compiler;
use crate::ast::{Argument, At};
use crate::error::{Action, Error, Result};
use crate::routine::Frame;
use crate::tla;
use crate::types::{Kind, Type, argument};
use std::rc::Rc;

impl Compiler<'_> {
    pub(crate) fn change_id(&mut self, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        if let Ok(id) = self.name_argument(arguments, "changeId", frame, at) {
            return Ok(tla::string(&id));
        }
        match argument(arguments, 0, "changeId") {
            Some(id) if matches!(self.types.of(id, &frame.environment)?, Type { kind: Kind::String, nullable: false, .. }) => self.expression(id, frame),
            _ => Err(Error::refused(at, "Unsupported change id of getVersion()", &Action::Change("a constant text"))),
        }
    }
}
