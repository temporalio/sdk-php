use super::Entry;
use super::call::{Call, shown};
use interpreter::host::{Content, Level, Stop};
use interpreter::value::{Array, Slot, Value};
use std::rc::Rc;

pub const FUNCTIONS: &[Entry] = &[
    ("define(string $constant_name, mixed $value, bool $case_insensitive = false)", define),
    ("defined(string $constant_name)", defined),
    ("constant(string $name)", constant),
];

fn define(call: &mut Call) -> Result<Value, Stop> {
    let name = call.string(0);
    if name.contains("::") {
        return Err(call.value_error(0, "cannot be a class constant"));
    }
    if call.flag(2) == Some(true) {
        call.notice(Level::Warning, "Argument #3 ($case_insensitive) is ignored since declaration of case-insensitive constants is no longer supported")?;
    }
    let Some(value) = without_references(&call.value(1), &mut vec![]) else {
        return Err(call.value_error(1, "cannot be a recursive array"));
    };
    let is_special = ["true", "false", "null"].contains(&name.to_ascii_lowercase().as_str());
    let is_defined = !is_special && call.machine.define(&name, value)?;
    if !is_defined {
        let shown = name.rsplit_once('\\').map_or(name.clone(), |(space, name)| format!("{}\\{name}", space.to_ascii_lowercase()));
        call.machine.notice(Level::Warning, &format!("Constant {shown} already defined"))?;
    }

    Ok(Value::Bool(is_defined))
}

fn without_references(value: &Value, open: &mut Vec<*const Array>) -> Option<Value> {
    let Value::Array(array) = value else { return Some(value.clone()) };
    if open.contains(&Rc::as_ptr(array)) {
        return None;
    }
    open.push(Rc::as_ptr(array));
    let mut result = Array::default();
    for (key, slot) in &array.items {
        result.insert(key.clone(), Slot::Value(without_references(&slot.value(), open)?));
    }
    open.pop();

    Some(result.into())
}

fn full_name(call: &mut Call) -> Result<String, Stop> {
    let name = call.string(0);
    let Some((class, constant)) = name.rsplit_once("::") else { return Ok(name) };
    let word = class.to_ascii_lowercase();
    if !["self", "static", "parent"].contains(&word.as_str()) {
        return Ok(name);
    }
    let frame = call.machine.frames().into_iter().next();
    let Some(scope) = frame.as_ref().and_then(|frame| frame.class.clone()) else {
        return Err(call.machine.raise("Error", &format!("Cannot access \"{word}\" when no class scope is active")));
    };
    let class = match word.as_str() {
        "self" => Some(scope),
        "static" => frame.and_then(|frame| frame.late_class),
        _ => call.machine.class(&scope, false)?.and_then(|class| class.parent),
    };
    match class {
        Some(class) => Ok(format!("{class}::{constant}")),
        None => Err(call.machine.raise("Error", "Cannot access \"parent\" when current class scope has no parent")),
    }
}

fn named(call: &mut Call, name: &str) -> Result<Option<Value>, Stop> {
    match name.strip_prefix('\\').unwrap_or(name).to_ascii_lowercase().as_str() {
        "true" => Ok(Some(Value::Bool(true))),
        "false" => Ok(Some(Value::Bool(false))),
        "null" => Ok(Some(Value::Null)),
        _ => call.machine.constant(name),
    }
}

fn is_refused_access(call: &mut Call, thrown: &Value) -> Result<bool, Stop> {
    let Value::Object(object) = thrown else { return Ok(false) };
    let fields = call.machine.object(object)?.fields;
    let message = fields.iter().find(|field| *field.name.bytes() == *b"message");

    Ok(message
        .is_some_and(|field| matches!(&field.content, Content::Slot(slot) if matches!(slot.value(), Value::Text(text) if text.starts_with(b"Cannot access ")))))
}

fn defined(call: &mut Call) -> Result<Value, Stop> {
    let name = full_name(call)?;
    match named(call, &name) {
        Ok(value) => Ok(Value::Bool(value.is_some())),
        Err(Stop::Thrown(thrown)) if is_refused_access(call, &thrown)? => Ok(Value::Bool(false)),
        Err(stop) => Err(stop),
    }
}

fn constant(call: &mut Call) -> Result<Value, Stop> {
    let name = full_name(call)?;
    if let Some(value) = named(call, &name)? {
        return Ok(value);
    }
    let message = match name.rsplit_once("::") {
        Some((class, _)) if call.machine.class(class, true)?.is_none() => format!("Class \"{class}\" not found"),
        Some(_) => format!("Undefined constant {name}"),
        None => format!("Undefined constant \"{}\"", shown(&name)),
    };

    Err(call.machine.raise("Error", &message))
}
