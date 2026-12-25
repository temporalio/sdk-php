use super::{Function, unsupported_arguments};
use crate::api::Call;
use crate::compiler::{Compiler, equal};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::Kind;
use crate::types::membership::Membership;
use crate::types::membership::membership;
use std::rc::Rc;

pub const COUNT: Function = Function { name: "count", result: Some(|_| Kind::Int.into()), translate: count, ..Function::PLAIN };
pub const IN_ARRAY: Function = Function { name: "in_array", translate: in_array, ..Function::PLAIN };

fn count(compiler: &mut Compiler, call: &Call, values: &[String], frame: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [error] if compiler.expression_type(&call.arguments[0].value, &frame.environment)?.kind == Kind::Throwable => format!("{error}.count"),
        [array] => format!("Len({array})"),
        _ => return unsupported_arguments(call),
    })
}

fn in_array(compiler: &mut Compiler, call: &Call, values: &[String], frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, arguments, .. } = call;
    let [needle, array, ..] = values else { return unsupported_arguments(call) };
    let [needle_kind, array_kind] = [&arguments[0], &arguments[1]].map(|argument| compiler.types.of(&argument.value, &frame.environment));
    let (needle_kind, array_kind) = (needle_kind?, array_kind?);
    let index = compiler.fresh("index");
    let value = format!("{array}[{index}].value");
    let test = match membership(arguments, &needle_kind, &array_kind) {
        Some(Membership::Equal) => format!("LooselySame({value}, {needle})"),
        _ => equal(&value, &array_kind.element_or_mixed(), needle, &needle_kind, at)?,
    };

    Ok(format!("(\\E {index} \\in 1..Len({array}) : {test})"))
}
