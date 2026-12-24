use super::{Compiler, OPAQUE, place};
use crate::ast::Function;
use crate::error::Result;
use crate::routine::Frame;
use crate::types::Kind;
use std::rc::Rc;

impl Compiler<'_> {
    pub(super) fn rejects_untyped_object(&mut self, handler: &Function, constructor: &Function, frame: &Rc<Frame>) -> Result<bool> {
        if handler.parameters.iter().any(|parameter| parameter.variadic) {
            return Ok(false);
        }
        for parameter in constructor.parameters.iter().skip(handler.parameters.len()) {
            let declared = self.types.declared(parameter.hint.as_ref())?;
            if !declared.is(&[Kind::Object, Kind::Enum]) || declared.nullable || parameter.default.is_some() || parameter.variadic {
                continue;
            }
            self.assume(format!(
                "The workflow method {}() does not declare the argument ${} of the constructor in {}. The SDK decodes the argument without its type {}, so the constructor raises a TypeError.",
                handler.name,
                parameter.name,
                place(&parameter.at),
                self.type_name(&declared)
            ));
            self.raise("TypeError", OPAQUE.into(), frame, &parameter.at)?;
            self.types.learn_message("TypeError");
            return Ok(true);
        }

        Ok(false)
    }
}
