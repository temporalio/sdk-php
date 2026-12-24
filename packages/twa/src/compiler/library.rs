use super::{Compiler, NULL, OPAQUE, place, unsupported};
use crate::ast::{Argument, At, Expr, Node};
use crate::error::Result;
use crate::prelude::{self, PRELUDE};
use crate::routine::Frame;
use crate::types::Kind;
use crate::{key_order, tla};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn library(&mut self, name: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        if let (Some(operator), [array]) = (key_order::operator(name), arguments)
            && key_order::is_exact(name, arguments, &self.types.of(&array.value, &frame.environment)?)
        {
            return Ok(format!("{operator}({})", self.expression(&array.value, frame)?));
        }
        if let Some(unknown) = self.types.unknown_array(name, arguments, &frame.environment)? {
            let place = place(at);
            self.assume_no_error(
                format!("The tool does not know the value that {name}() gives in {place}. It takes the result as a value that the model does not know and assumes that the call raises no PHP error."),
                format!("the call of {name}() in {place} raises no PHP error"),
            );
            let read = if matches!(name, "usort" | "uasort" | "uksort") { 1 } else { arguments.len() };
            let values: Vec<_> = arguments.iter().take(read).map(|argument| &argument.value).collect();
            if unknown.kind != Kind::Array {
                return self.opaque(&values, frame);
            }
            let values = self.operands(&values, frame)?;
            return Ok(format!("[position \\in DOMAIN {} |-> {}]", values[0], tla::entry("position - 1", OPAQUE)));
        }
        if let ("array_filter_true", [array]) = (name, arguments)
            && let Node::Closure(same) = prelude::arrow(at, "", 1, |arguments| arguments[0].value.node.clone())
            && let Some(value) = self.each("array_filter", &array.value, &same, frame, at)?
        {
            return Ok(value);
        }
        let each = match (name, arguments) {
            ("array_map", [callback, array]) if self.pure => Some((callback, array)),
            ("array_filter", [array, callback]) => Some((callback, array)),
            _ => None,
        };
        if let Some((Argument { value: Expr { node: Node::Closure(callback), .. }, .. }, array)) = each
            && let Some(value) = self.each(name, &array.value, callback, frame, at)?
        {
            return Ok(value);
        }
        if self.pure && each.is_some() {
            return unsupported(at, format_args!("callback of {name}()"));
        }

        self.user_method(PRELUDE, name, NULL.into(), arguments, frame, at)
    }
}
