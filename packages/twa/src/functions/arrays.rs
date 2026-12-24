use super::{Function, computed, first, unsupported_arguments};
use crate::api::Call;
use crate::ast::Node;
use crate::compiler::{Compiler, equal, range_message, unsupported};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::{Kind, Objects, Type, UNTYPED, has_distinct_texts, is_unknown_array, sums_integers};
use std::rc::Rc;

pub const COUNT: Function =
    Function { name: "count", array: Some(0), unpacked: Some(Kind::Int), result: |_| Kind::Int.into(), translate: count, ..Function::PLAIN };
pub const ARRAY_SUM: Function =
    Function { name: "array_sum", array: Some(0), unpacked: Some(Kind::Int), result: array_sum_result, translate: array_sum, ..Function::PLAIN };
pub const ARRAY_SHIFT: Function =
    Function { name: "array_shift", array: Some(0), has_effect: true, result: |types| first(types).without_keys().at_key(None, 0), ..Function::PLAIN };
pub const ARRAY_POP: Function =
    Function { name: "array_pop", array: Some(0), has_effect: true, result: |types| first(types).without_keys().at_key(None, 0), ..Function::PLAIN };
pub const ARRAY_VALUES: Function = Function { name: "array_values", array: Some(0), result: array_values_result, translate: array_values, ..Function::PLAIN };
pub const ARRAY_KEYS: Function = Function { name: "array_keys", array: Some(0), result: array_keys_result, translate: array_keys, ..Function::PLAIN };
pub const ARRAY_SLICE: Function = Function { name: "array_slice", array: Some(0), result: array_slice_result, translate: array_slice, ..Function::PLAIN };
pub const ARRAY_FILL_KEYS: Function =
    Function { name: "array_fill_keys", array: Some(0), takes_any: Some(1), result: array_fill_keys_result, translate: array_fill_keys, ..Function::PLAIN };
pub const ARRAY_UNIQUE: Function = Function { name: "array_unique", array: Some(0), result: array_unique_result, translate: array_unique, ..Function::PLAIN };
pub const ARRAY_MERGE: Function = Function { name: "array_merge", result: array_merge_result, translate: array_merge, ..Function::PLAIN };
pub const IN_ARRAY: Function = Function {
    name: "in_array",
    array: Some(1),
    takes_any: Some(0),
    unpacked: Some(Kind::Bool),
    result: |types| computed(Kind::Bool, types),
    translate: in_array,
    ..Function::PLAIN
};
pub const ARRAY_KEY_EXISTS: Function = Function {
    name: "array_key_exists",
    array: Some(1),
    unpacked: Some(Kind::Bool),
    result: |types| computed(Kind::Bool, types),
    translate: array_key_exists,
    ..Function::PLAIN
};

fn count(compiler: &mut Compiler, call: &Call, values: &[String], frame: &Rc<Frame>) -> Result<String> {
    let &Call { arguments, .. } = call;
    Ok(match values {
        [error] if compiler.expression_type(&arguments[0].value, &frame.environment)?.kind == Kind::Throwable => format!("{error}.count"),
        [array] => format!("Len({array})"),
        _ => return unsupported_arguments(call),
    })
}

fn array_sum(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    let &Call { at, .. } = call;
    Ok(match values {
        [array] => format!("Sum({array}, {})", range_message(at)),
        _ => return unsupported_arguments(call),
    })
}

fn array_values(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [array] => format!("ArrayValues({array})"),
        _ => return unsupported_arguments(call),
    })
}

fn array_keys(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [array] => format!("ArrayKeys({array})"),
        _ => return unsupported_arguments(call),
    })
}

fn array_slice(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [array, offset] => format!("Slice({array}, {offset}, Len({array}))"),
        [array, offset, length] => format!("Slice({array}, {offset}, {length})"),
        _ => return unsupported_arguments(call),
    })
}

fn array_fill_keys(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [keys, value] => format!("FillKeys({keys}, {value})"),
        _ => return unsupported_arguments(call),
    })
}

fn array_unique(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [array] => format!("Unique({array})"),
        _ => return unsupported_arguments(call),
    })
}

fn array_merge(_: &mut Compiler, call: &Call, values: &[String], _: &Rc<Frame>) -> Result<String> {
    Ok(match values {
        [first, rest @ ..] => rest.iter().fold(format!("Renumbered({first})"), |merged, array| format!("Merged({merged}, {array})")),
        _ => return unsupported_arguments(call),
    })
}

fn in_array(compiler: &mut Compiler, call: &Call, values: &[String], frame: &Rc<Frame>) -> Result<String> {
    let &Call { at, arguments, .. } = call;
    let is_strict = matches!(arguments.get(2).map(|argument| &argument.value.node), Some(Node::Bool(true)));
    Ok(match values {
        [needle, array, _] if is_strict => {
            let element = compiler.types.of(&arguments[1].value, &frame.environment)?.element_or_mixed();
            let index = compiler.fresh("index");
            let test = equal(&format!("{array}[{index}].value"), &element, needle, &compiler.types.of(&arguments[0].value, &frame.environment)?, at)?;
            format!("(\\E {index} \\in 1..Len({array}) : {test})")
        }
        [needle, array] => {
            let element = compiler.types.of(&arguments[1].value, &frame.environment)?.element_or_mixed();
            let is_comparable =
                |kind: &Type| kind.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Null, Kind::Never]) || kind.kind == Kind::Mixed && kind.class.is_none();
            if !is_comparable(&element) || !is_comparable(&compiler.types.of(&arguments[0].value, &frame.environment)?) {
                return unsupported(at, "comparison of in_array() without the argument true");
            }
            let index = compiler.fresh("index");
            format!("(\\E {index} \\in 1..Len({array}) : LooselySame({array}[{index}].value, {needle}))")
        }
        _ => return unsupported_arguments(call),
    })
}

fn array_key_exists(compiler: &mut Compiler, call: &Call, values: &[String], frame: &Rc<Frame>) -> Result<String> {
    let &Call { arguments, .. } = call;
    Ok(match values {
        [key, array] => format!("HasKey({array}, {})", compiler.key(&arguments[0].value, key, frame)?),
        _ => return unsupported_arguments(call),
    })
}

fn array_sum_result(types: &[Type]) -> Type {
    if types.first().is_some_and(|array| !sums_integers(array)) {
        return Type::opaque(UNTYPED);
    }
    computed(Kind::Int, types)
}

fn array_values_result(types: &[Type]) -> Type {
    if types.iter().any(|kind| matches!(kind.objects, Objects::Keys(_) | Objects::Unknown)) {
        return Type { objects: Objects::Unknown, ..first(types) }.without_keys();
    }
    first(types).without_keys()
}

fn array_keys_result(types: &[Type]) -> Type {
    if types.first().is_some_and(is_unknown_array) {
        return Type::opaque("array");
    }
    Type::list(Some(Type::data_mix()))
}

fn array_slice_result(types: &[Type]) -> Type {
    if types.iter().any(|kind| matches!(kind.objects, Objects::Keys(_) | Objects::Unknown)) {
        return Type { objects: Objects::Unknown, ..first(types) }.without_keys();
    }
    if types.iter().skip(1).any(Type::is_opaque) {
        return Type::opaque("array");
    }
    first(types).without_keys()
}

fn array_fill_keys_result(types: &[Type]) -> Type {
    if types.first().is_some_and(Type::is_opaque) {
        return Type::opaque("array");
    }
    Type::list(types.get(1).cloned())
}

fn array_unique_result(types: &[Type]) -> Type {
    if types.len() > 1 || !types.iter().all(has_distinct_texts) {
        return Type::opaque("array");
    }
    first(types).without_keys()
}

fn array_merge_result(types: &[Type]) -> Type {
    if types.iter().any(|kind| matches!(kind.objects, Objects::Keys(_) | Objects::Unknown)) {
        return Type { objects: Objects::Unknown, ..first(types) }.without_keys();
    }
    if types.iter().any(Type::is_opaque) {
        return Type::opaque("array");
    }
    let merged = types.iter().cloned().reduce(Type::join).unwrap_or_else(|| Type::list(None));
    let is_renumbered = merged.keys.iter().any(|keys| keys.iter().any(|(key, _)| key.parse::<i64>().is_ok()));
    if is_renumbered { merged.without_keys() } else { merged }
}
