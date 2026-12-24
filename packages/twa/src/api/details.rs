use crate::ast::{Argument, At};
use crate::compiler::{Compiler, NULL};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Kind, Type, Types};
use std::rc::Rc;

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
