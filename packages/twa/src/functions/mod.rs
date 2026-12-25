mod arrays;
mod effects;
mod numbers;
mod tests;

use crate::api::Call;
use crate::compiler::{Compiler, unsupported};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Kind, Type};
use std::rc::Rc;

pub struct Function {
    pub name: &'static str,
    pub integers: usize,
    pub result: Option<fn(&[Type]) -> Type>,
    pub translate: fn(&mut Compiler, &Call, &[String], &Rc<Frame>) -> Result<String>,
}

const FUNCTIONS: [Function; 13] = [
    numbers::ABS,
    numbers::MIN,
    numbers::MAX,
    numbers::INTDIV,
    arrays::COUNT,
    arrays::IN_ARRAY,
    tests::IS_NULL,
    tests::IS_ARRAY,
    tests::IS_STRING,
    tests::IS_INT,
    tests::IS_BOOL,
    effects::USLEEP,
    effects::ERROR_LOG,
];

impl Function {
    pub const PLAIN: Self = Self { name: "", integers: 0, result: None, translate: |_, call, _, _| unsupported_arguments(call) };
}

pub fn find(name: &str) -> Option<&'static Function> {
    FUNCTIONS.iter().find(|function| function.name == name)
}

fn unsupported_arguments<T>(call: &Call) -> Result<T> {
    unsupported(call.at, format_args!("arguments of {}()", call.name))
}

fn computed(kind: Kind, types: &[Type]) -> Type {
    if types.iter().any(Type::is_opaque) { Type::opaque(kind.to_string()) } else { Type::from(kind) }
}
