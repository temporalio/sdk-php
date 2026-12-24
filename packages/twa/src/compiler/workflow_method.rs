use super::{Compiler, unsupported};
use crate::api::{self, facade};
use crate::ast::{Argument, At};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::Type;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn workflow_method(&mut self, name: &str, arguments: &[Argument], kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        match facade::translation(name) {
            Some(translate) => translate(self, &api::Call { at, name, arguments }, kind, frame),
            None => unsupported(at, format_args!("call Workflow::{name}()")),
        }
    }

    pub(crate) fn unknown_result(&mut self, call: &api::Call, frame: &Rc<Frame>) -> Result<String> {
        self.in_options(call.name.ends_with("Stub"), |compiler| compiler.opaque(&call.values(0), frame))
    }
}
