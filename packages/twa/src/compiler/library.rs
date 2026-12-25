use super::{Compiler, NULL, unsupported};
use crate::ast::{Argument, At, Expr, Node};
use crate::error::Result;
use crate::library::LIBRARY;
use crate::php::Order;
use crate::php::facts;
use crate::prelude;
use crate::routine::Frame;
use crate::types::Kind;
use crate::types::is_unknown_array;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn library(&mut self, name: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        if let Some(unknown) = self.types.unknown_array(name, arguments, &frame.environment)? {
            let order = facts(name).order();
            let read = if order.is_some() && !name.starts_with("preg_match") { 1 } else { arguments.len() };
            let values: Vec<_> = arguments.iter().take(read).map(|argument| &argument.value).collect();
            let array = self.types.of(values[0], &frame.environment)?;
            if order.is_none() || arguments.len() > 1 || array.nullable || !array.is(&[Kind::Array, Kind::Never]) && !is_unknown_array(&array) {
                self.list_library_call(format!("{}()", name.trim_end_matches("_true")), at)?;
            }
            if unknown.kind != Kind::Array || order != Some(Order::List) {
                return self.opaque(&values, frame);
            }
            let values = self.operands(&values, frame)?;
            return Ok(format!("UnorderedArray({})", values[0]));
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

        self.user_method(LIBRARY, name, NULL.into(), arguments, frame, at)
    }
}
