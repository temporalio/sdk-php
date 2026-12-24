use super::{Call, Method, Unit};
use crate::compiler::{Compiler, outside_the_range};
use crate::error::{Action, Error, Result};
use crate::routine::Frame;
use crate::tla;
use crate::types::{Kind, Type};
use serde_json::Value;
use std::rc::Rc;

pub const GET_VERSION: Unit = Unit {
    method: Method {
        name: "getVersion",
        model: "A new run gets the maximum version. The checks `StandardStarts_<name>` also use the minimum version.",
        sends: true,
        needs_yield: false,
        result: |_, _, _| Ok(Type::promise(Kind::Int)),
    },
    translate,
};

fn translate(compiler: &mut Compiler, call: &Call, _: &Type, frame: &Rc<Frame>) -> Result<String> {
    let id = compiler.change_id(call.arguments, frame, call.at)?;
    let (minimum, maximum) = (bound(compiler, call, 1, "minSupported", frame)?, bound(compiler, call, 2, "maxSupported", frame)?);
    if minimum.as_i64() > maximum.as_i64() {
        return Err(Error::refused(
            call.at,
            format!("The minimum version {minimum} of getVersion() is larger than the maximum version {maximum}"),
            &Action::Do("The Go SDK of RoadRunner fails each workflow task at this call. Give a minimum version that is not larger than the maximum version"),
        ));
    }
    compiler.versioned = true;

    compiler.call("getVersion", vec![("change", id), ("minimum", tla::literal(&minimum)), ("maximum", tla::literal(&maximum))], frame, call.at)
}

fn bound(compiler: &Compiler, call: &Call, position: usize, name: &str, frame: &Frame) -> Result<Value> {
    let value =
        call.argument(position, name).and_then(|value| compiler.project.evaluate(value, frame.environment.constant_scope(value)).ok()).filter(Value::is_i64);
    let value = value.ok_or_else(|| Error::refused(call.at, format!("Unsupported {name} of getVersion()"), &Action::Change("a constant integer")))?;

    if tla::outside_the_model(&value).is_some() { Err(outside_the_range(call.at)) } else { Ok(value) }
}
