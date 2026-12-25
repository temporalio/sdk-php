use super::{Function, computed, unsupported_arguments};
use crate::api::Call;
use crate::compiler::{Compiler, unsupported};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::Kind;
use std::rc::Rc;

pub const SPRINTF: Function = Function {
    name: "sprintf",
    converts_to_text: true,
    unpacked: Some(Kind::String),
    result: |types| computed(Kind::String, types),
    translate: sprintf,
    ..Function::PLAIN
};
pub const IMPLODE: Function =
    Function { name: "implode", texts: 1, unpacked: Some(Kind::String), result: |types| computed(Kind::String, types), translate: implode, ..Function::PLAIN };
pub const TRIM: Function = Function {
    name: "trim",
    texts: 1,
    converts_to_text: true,
    unpacked: Some(Kind::String),
    result: |types| computed(Kind::String, types),
    translate: trim,
    ..Function::PLAIN
};
pub const STRTOLOWER: Function = Function {
    name: "strtolower",
    texts: 1,
    converts_to_text: true,
    unpacked: Some(Kind::String),
    result: |types| computed(Kind::String, types),
    translate: strtolower,
    ..Function::PLAIN
};
pub const STRTOUPPER: Function = Function {
    name: "strtoupper",
    texts: 1,
    converts_to_text: true,
    unpacked: Some(Kind::String),
    result: |types| computed(Kind::String, types),
    translate: strtoupper,
    ..Function::PLAIN
};
pub const STRLEN: Function = Function {
    name: "strlen",
    texts: 1,
    converts_to_text: true,
    unpacked: Some(Kind::Int),
    result: |types| computed(Kind::Int, types),
    translate: length,
    ..Function::PLAIN
};
pub const MB_STRLEN: Function = Function {
    name: "mb_strlen",
    texts: 1,
    converts_to_text: true,
    unpacked: Some(Kind::Int),
    result: |types| computed(Kind::Int, types),
    translate: length,
    ..Function::PLAIN
};
pub const STR_CONTAINS: Function = Function {
    name: "str_contains",
    texts: 2,
    converts_to_text: true,
    unpacked: Some(Kind::Bool),
    result: |types| computed(Kind::Bool, types),
    translate: str_contains,
    ..Function::PLAIN
};
pub const STR_STARTS_WITH: Function = Function {
    name: "str_starts_with",
    texts: 2,
    converts_to_text: true,
    unpacked: Some(Kind::Bool),
    result: |types| computed(Kind::Bool, types),
    translate: str_starts_with,
    ..Function::PLAIN
};

fn sprintf(compiler: &mut Compiler, call: &Call, values: &[String], frame: &Rc<Frame>) -> Result<String> {
    let &Call { arguments, .. } = call;
    let format = compiler.types.format(arguments, &frame.environment).unwrap_or_default();

    compiler.sprintf(&format, arguments, values, frame)
}

fn implode(compiler: &mut Compiler, call: &Call, values: &[String], frame: &Rc<Frame>) -> Result<String> {
    let &Call { arguments, .. } = call;
    Ok(match values {
        [glue, array] => {
            let element = compiler.types.of(&arguments[1].value, &frame.environment)?.element_or_mixed();
            if !element.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Null, Kind::Mixed]) {
                return unsupported(&arguments[1].value.at, format_args!("element of the type {} in implode()", element.kind));
            }
            format!("Implode({glue}, Values({array}))")
        }
        _ => return unsupported_arguments(call),
    })
}

fn trim(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [text] => format!("Trim({text})"),
        _ => return unsupported_arguments(call),
    })
}

fn strtolower(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [text] => format!("ToLower({text})"),
        _ => return unsupported_arguments(call),
    })
}

fn strtoupper(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [text] => format!("ToUpper({text})"),
        _ => return unsupported_arguments(call),
    })
}

fn length(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [text] => format!("ByteLength({text})"),
        _ => return unsupported_arguments(call),
    })
}

fn str_contains(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [text, part] => format!("Contains({text}, {part})"),
        _ => return unsupported_arguments(call),
    })
}

fn str_starts_with(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [text, part] => format!("StartsWith({text}, {part})"),
        _ => return unsupported_arguments(call),
    })
}
