use super::{Function, computed, unsupported_arguments};
use crate::api::Call;
use crate::compiler::Compiler;
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Kind, Type, UNTYPED};
use std::rc::Rc;

pub const ABS: Function = Function { name: "abs", integers: 1, result: Some(abs_result), translate: abs };
pub const MIN: Function = Function { name: "min", integers: 2, result: Some(min_result), translate: min };
pub const MAX: Function = Function { name: "max", integers: 2, result: Some(min_result), translate: max };
pub const INTDIV: Function = Function { name: "intdiv", integers: 2, result: Some(|types| computed(Kind::Int, types)), ..Function::PLAIN };

fn abs(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [value] => format!("(IF {value} < 0 THEN -{value} ELSE {value})"),
        _ => return unsupported_arguments(call),
    })
}

fn min(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [first, second] => format!("Min({first}, {second})"),
        _ => return unsupported_arguments(call),
    })
}

fn max(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [first, second] => format!("Max({first}, {second})"),
        _ => return unsupported_arguments(call),
    })
}

fn abs_result(types: &[Type]) -> Type {
    if types.iter().any(|kind| kind.is_opaque() && kind.class.as_deref() != Some("int")) {
        return Type::opaque(UNTYPED);
    }
    computed(Kind::Int, types)
}

fn min_result(types: &[Type]) -> Type {
    if types.iter().any(|kind| kind.is_opaque() && kind.class.as_deref() != Some("int")) {
        return Type::opaque(UNTYPED);
    }
    if types.iter().any(|kind| kind.is(&[Kind::String, Kind::Bool, Kind::Null, Kind::Array])) {
        return Type::opaque(UNTYPED);
    }
    computed(Kind::Int, types)
}
