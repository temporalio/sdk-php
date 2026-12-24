mod arrays;
mod effects;
mod numbers;
mod tests;
mod texts;

use crate::api::Call;
use crate::compiler::{Compiler, unsupported};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Kind, Type};
use std::rc::Rc;

pub struct Function {
    pub name: &'static str,
    pub integers: usize,
    pub texts: usize,
    pub converts_to_text: bool,
    pub array: Option<usize>,
    pub takes_any: Option<usize>,
    pub has_effect: bool,
    pub unpacked: Option<Kind>,
    pub result: fn(&[Type]) -> Type,
    pub translate: fn(&mut Compiler, &Call, &[String], &Rc<Frame>) -> Result<String>,
}

const FUNCTIONS: [Function; 33] = [
    numbers::ABS,
    numbers::MIN,
    numbers::MAX,
    numbers::INTDIV,
    numbers::RANGE,
    arrays::COUNT,
    arrays::ARRAY_SUM,
    arrays::ARRAY_SHIFT,
    arrays::ARRAY_POP,
    arrays::ARRAY_VALUES,
    arrays::ARRAY_KEYS,
    arrays::ARRAY_SLICE,
    arrays::ARRAY_FILL_KEYS,
    arrays::ARRAY_UNIQUE,
    arrays::ARRAY_MERGE,
    arrays::IN_ARRAY,
    arrays::ARRAY_KEY_EXISTS,
    texts::SPRINTF,
    texts::IMPLODE,
    texts::TRIM,
    texts::STRTOLOWER,
    texts::STRTOUPPER,
    texts::STRLEN,
    texts::MB_STRLEN,
    texts::STR_CONTAINS,
    texts::STR_STARTS_WITH,
    tests::IS_NULL,
    tests::IS_ARRAY,
    tests::IS_STRING,
    tests::IS_INT,
    tests::IS_BOOL,
    effects::USLEEP,
    effects::ERROR_LOG,
];

impl Function {
    pub const PLAIN: Self = Self {
        name: "",
        integers: 0,
        texts: 0,
        converts_to_text: false,
        array: None,
        takes_any: None,
        has_effect: false,
        unpacked: None,
        result: |_| Type::opaque("mixed"),
        translate: |_, call, _, _| unsupported_arguments(call),
    };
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

fn first(types: &[Type]) -> Type {
    types.first().cloned().unwrap_or_else(|| Kind::Mixed.into())
}
