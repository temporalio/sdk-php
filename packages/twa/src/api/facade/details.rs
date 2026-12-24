use super::{Method, Unit};
use crate::ast::{Argument, At};
use crate::compiler::{Compiler, NULL};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Kind, Type, Types};
use std::rc::Rc;

pub const GET_CURRENT_DETAILS: Unit = Unit {
    method: Method {
        name: "getCurrentDetails",
        model: "The value of the last `Workflow::setCurrentDetails()` of the run, or `null`.",
        sends: false,
        needs_yield: false,
        result: |types, _, _| Ok(get_type(types)),
    },
    translate: |compiler, _, _, _| Ok(get(compiler)),
};

pub const SET_CURRENT_DETAILS: Unit = Unit {
    method: Method {
        name: "setCurrentDetails",
        model: "Keeps the value for `Workflow::getCurrentDetails()`. It sends no command.",
        sends: false,
        needs_yield: false,
        result: |_, _, _| Ok(set_type()),
    },
    translate: |compiler, call, _, frame| set(compiler, call.arguments, frame, call.at),
};

const FIELD: &str = "details";

pub fn get_type(types: &Types) -> Type {
    types.details().or_null()
}

pub fn get(compiler: &mut Compiler) -> String {
    compiler.types.read_back(FIELD);
    compiler.add_field(FIELD, NULL);

    format!("{}.{FIELD}", compiler.state())
}

pub fn set_type() -> Type {
    Kind::Null.into()
}

pub fn set(compiler: &mut Compiler, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
    let values = compiler.values(arguments, frame)?;
    let ([argument], [value]) = (arguments, values.as_slice()) else { return Ok(NULL.into()) };
    let kind = compiler.types.of(&argument.value, &frame.environment)?;
    compiler.types.learn_details(kind);
    if !compiler.types.is_read_back(FIELD) {
        return Ok(NULL.into());
    }
    compiler.add_field(FIELD, NULL);

    compiler.call("setDetails", vec![("value", value.clone())], frame, at)
}
