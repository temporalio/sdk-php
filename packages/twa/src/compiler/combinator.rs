use super::{Compiler, unsupported};
use crate::api::failures::{self};
use crate::ast::{Argument, At};
use crate::error::Result;
use crate::routine::Frame;
use crate::tla;
use crate::types::{Kind, REJECTED_VALUE, Type};
use std::rc::Rc;

const LENGTH_EXCEPTION: &str = "React\\Promise\\Exception\\LengthException";

impl<'a> Compiler<'a> {
    pub(super) fn combinator(&mut self, name: &str, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let Some(argument) = arguments.first().map(|argument| &argument.value) else {
            return unsupported(at, "call without arguments");
        };
        let kind = self.expression_type(argument, &frame.environment)?;
        let values = self.values(arguments, frame)?;
        let value = &values[0];
        if name == "reject" {
            if kind.kind == Kind::Throwable && !kind.nullable {
                failures::thrown(self, argument, value, frame)?;
                return self.call("rejected", vec![("value", value.clone())], frame, at);
            }
            if kind.is_opaque() || !self.types.is_value(&kind)? {
                return unsupported(at, "non-throwable reason in Promise::reject()");
            }
            let class = self.throwable(REJECTED_VALUE)?;
            let error = format!("([value |-> {value}] @@ Throwable({class}, \"\", Null))");
            return self.call("rejected", vec![("value", error)], frame, at);
        }
        if name == "resolve" {
            if self.types.is_unknown(&kind)? {
                return unsupported(at, "value that the model does not know in Promise::resolve()");
            }
            if kind.is(&[Kind::Promise, Kind::Scope]) && !kind.nullable {
                return Ok(value.clone());
            }
            if !self.types.is_value(&kind)? {
                return unsupported(at, format_args!("argument of Promise::{name}()"));
            }
            return self.call("resolved", vec![("value", value.clone())], frame, at);
        }
        let (element, promises, value) = self.promise_list(name, &kind, value, frame, at)?;
        let mut operation = vec![("promises", promises)];
        if name == "some" {
            let Some(count) = arguments.get(1) else { return unsupported(at, "missing count in Promise::some()") };
            if self.expression_type(&count.value, &frame.environment)?.kind != Kind::Int {
                return unsupported(at, "count in Promise::some()");
            }
            operation.push(("count", values[1].clone()));
        }
        if matches!(name, "any" | "some") {
            self.throwable(LENGTH_EXCEPTION)?;
        }
        if matches!(name, "any" | "race") {
            let gives_object = element.element.as_ref().is_some_and(|given| given.kind == Kind::Object);
            operation.push(("links", if gives_object { operation[0].1.clone() } else { tla::sequence([]) }));
        }
        if matches!(name, "all" | "some") {
            operation.push(("keys", format!("Keys({value})")));
        }

        self.call(name, operation, frame, at)
    }

    pub(crate) fn listed_item(&self, name: &str, list: &Type, at: &At) -> Result<(Type, bool)> {
        let element = list.element.as_ref().map_or_else(|| Kind::Promise.into(), |element| (**element).clone());
        let is_mixed = element.kind == Kind::Ambiguous && element.element.is_some();
        let has_values = element.nullable || !is_mixed && !element.is(&[Kind::Promise, Kind::Scope]);
        if list.kind != Kind::Array || list.nullable || has_values && !self.types.gives_promises_or_values(list)? {
            return unsupported(at, format_args!("argument of Promise::{name}()"));
        }

        Ok((element, has_values))
    }

    pub(crate) fn promise_list(&mut self, name: &str, kind: &Type, value: &str, frame: &Rc<Frame>, at: &At) -> Result<(Type, String, String)> {
        let (element, has_values) = self.listed_item(name, kind, at)?;
        if has_values {
            let list = self.slot(frame, "list");
            self.store(&list, value, at)?;
            let promises = self.call("promised", vec![("values", format!("Values({})", self.load(&list)))], frame, at)?;
            return Ok((element, format!("{promises}.promise"), self.load(&list)));
        }
        let index = self.fresh("i");
        let promise = self.promise(format!("{value}[{index}].value"), &element);

        Ok((element, format!("[{index} \\in 1..Len({value}) |-> {promise}]"), value.into()))
    }
}
