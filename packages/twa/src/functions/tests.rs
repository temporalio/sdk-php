use super::{Function, computed, first, unsupported_arguments};
use crate::api::Call;
use crate::compiler::{Compiler, OPAQUE};
use crate::error::Result;
use crate::routine::Frame;
use crate::tla;
use crate::type_tests::{TypeTest, type_test};
use crate::types::{Kind, Type};
use std::rc::Rc;

pub const IS_NULL: Function =
    Function { name: "is_null", takes_any: Some(0), unpacked: Some(Kind::Bool), result: is_null_result, translate: is_null, ..Function::PLAIN };
pub const IS_ARRAY: Function = Function {
    name: "is_array",
    takes_any: Some(0),
    unpacked: Some(Kind::Bool),
    result: |types| is_array_result("is_array", types),
    translate: is_of_type,
    ..Function::PLAIN
};
pub const IS_STRING: Function = Function {
    name: "is_string",
    takes_any: Some(0),
    unpacked: Some(Kind::Bool),
    result: |types| is_array_result("is_string", types),
    translate: is_of_type,
    ..Function::PLAIN
};
pub const IS_INT: Function = Function {
    name: "is_int",
    takes_any: Some(0),
    unpacked: Some(Kind::Bool),
    result: |types| is_array_result("is_int", types),
    translate: is_of_type,
    ..Function::PLAIN
};
pub const IS_BOOL: Function = Function {
    name: "is_bool",
    takes_any: Some(0),
    unpacked: Some(Kind::Bool),
    result: |types| is_array_result("is_bool", types),
    translate: is_of_type,
    ..Function::PLAIN
};

fn is_null(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [value] => format!("({value} = Null)"),
        _ => return unsupported_arguments(call),
    })
}

fn is_of_type(compiler: &mut Compiler, call: &Call, values: &[String], frame: &Rc<Frame>) -> Result<String> {
    let &Call { name, arguments, .. } = call;
    Ok(match values {
        [value] => match type_test(name, &compiler.types.of(&arguments[0].value, &frame.environment)?) {
            TypeTest::Known(answer) => tla::boolean(answer).into(),
            TypeTest::UnlessNull => format!("({value} /= Null)"),
            TypeTest::Integer => format!("({value} \\in Int)"),
            TypeTest::Shown => format!("HasType({value}, {})", tla::string(name)),
            TypeTest::Unknown => OPAQUE.into(),
        },
        _ => return unsupported_arguments(call),
    })
}

fn is_null_result(types: &[Type]) -> Type {
    if types.first().is_some_and(Type::tells_null) {
        return Kind::Bool.into();
    }
    computed(Kind::Bool, types)
}

fn is_array_result(name: &str, types: &[Type]) -> Type {
    match type_test(name, &first(types)) {
        TypeTest::Unknown => Type::opaque("bool"),
        _ => Kind::Bool.into(),
    }
}
