use super::{Function, computed, unsupported_arguments};
use crate::api::Call;
use crate::compiler::{Compiler, unsupported};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Kind, Type, UNTYPED};
use std::rc::Rc;

pub const ABS: Function = Function { name: "abs", integers: 1, unpacked: Some(Kind::Int), result: abs_result, translate: abs, ..Function::PLAIN };
pub const MIN: Function = Function { name: "min", integers: 2, unpacked: Some(Kind::Int), result: min_result, translate: min, ..Function::PLAIN };
pub const MAX: Function = Function { name: "max", integers: 2, unpacked: Some(Kind::Int), result: min_result, translate: max, ..Function::PLAIN };
pub const INTDIV: Function = Function { name: "intdiv", integers: 2, result: |types| computed(Kind::Int, types), ..Function::PLAIN };
pub const RANGE: Function = Function { name: "range", result: |_| Type::list(Some(Kind::Int.into())), translate: range, ..Function::PLAIN };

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

fn range(compiler: &mut Compiler, call: &Call, values: &[String], frame: &Rc<Frame>) -> Result<String> {
    let &Call { arguments, .. } = call;
    Ok(match values {
        [from, to] => {
            for argument in arguments {
                let bound = compiler.types.of(&argument.value, &frame.environment)?;
                if bound.kind != Kind::Int || bound.nullable {
                    return unsupported(&argument.value.at, "argument of range() that is not an integer");
                }
            }
            format!("RangeArray({from}, {to})")
        }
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
