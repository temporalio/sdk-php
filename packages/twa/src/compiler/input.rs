use super::{Compiler, NULL, OPAQUE, unsupported};
use crate::ast::{Argument, Expr};
use crate::error::Result;
use crate::routine::Frame;
use crate::tla;
use crate::types::{Kind, Type, argument, has_object};
use serde_json::Value;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn input_part(&mut self, owner: &Expr, name: &str, arguments: &[Argument], input: &Type, kind: &Type, frame: &Rc<Frame>) -> Result<String> {
        let at = &owner.at;
        self.follow_input(owner);
        self.expression(owner, frame)?;
        let Some(values) = &input.values else {
            self.types.learn_unknown_input();
            self.assume_unknown(&format!("the result of {name}()"), at);
            return self.opaque(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame);
        };
        if name == "count" {
            return Ok(values.len().to_string());
        }
        if name == "isEmpty" {
            return Ok(tla::boolean(values.is_empty()).into());
        }
        let declared = if name == "getValues" { Kind::Mixed.into() } else { self.types.payload_type(arguments, &frame.environment)? };
        let decodes = |value: &Value| match declared.kind {
            Kind::Mixed => !has_object(value),
            Kind::Null => true,
            Kind::Array => value.is_array() || value.is_object(),
            Kind::Int => value.is_i64(),
            Kind::String => value.is_string(),
            Kind::Bool => value.is_boolean() && declared.class.is_none(),
            _ => false,
        };
        let check = |value: &Value| if decodes(value) { Ok(()) } else { unsupported(at, format_args!("{name}() of the value {value} with this type")) };
        if name == "getValues" {
            values.iter().try_for_each(check)?;
            return Ok(tla::literal(&Value::Array(values.to_vec())));
        }
        let Some(index) = argument(arguments, 0, "index") else { return unsupported(at, "getValue() without an index") };
        if let Ok(position) = self.project.evaluate(index, frame.environment.constant_scope(index)) {
            let Some(position) = position.as_u64() else { return unsupported(at, "getValue() with this index") };
            return match values.get(position as usize) {
                Some(_) if declared.kind == Kind::Null => Ok(NULL.into()),
                Some(value) if declared.kind == Kind::Object && !self.pure => {
                    let place = self.slot(frame, "object");
                    self.source = "\"arguments\", \"signals\" or \"updates\"";
                    self.hydrate(declared.class.as_deref().unwrap_or_default(), value, "value of getValue()", &place, at, frame)
                }
                Some(value) => check(value).map(|()| tla::literal(value)),
                None if position == 0 && declared.is(&[Kind::Mixed, Kind::Null]) => Ok(NULL.into()),
                None => self.raise("OutOfBoundsException", tla::string(&format!("Index {position} is out of bounds.")), frame, at),
            };
        }
        if self.types.of(index, &frame.environment)?.kind != Kind::Int || kind.is_opaque() {
            return unsupported(at, "getValue() with an index that the model does not know");
        }
        values.iter().try_for_each(check)?;
        let index = self.expression(index, frame)?;
        let list = tla::literal(&Value::Array(values.to_vec()));
        if self.pure {
            return unsupported(at, "getValue() with a variable index in a condition");
        }
        let place = self.slot(frame, "index");
        self.store(&place, &index, at)?;
        let (failed, read) = (self.next(frame, at), self.next(frame, at));
        self.branch(&format!("{} \\in 0..{}", self.load(&place), values.len() as i64 - 1), &read, &failed, &failed, at)?;
        self.raise("OutOfBoundsException", OPAQUE.into(), frame, at)?;
        self.jump(&read, &read, at)?;

        Ok(format!("{list}[{} + 1].value", self.load(&place)))
    }
}
