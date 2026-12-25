use super::call::{Call, given, lossy};
use super::callback;
use interpreter::host::{Level, Stop};
use interpreter::number::{exact_text, numeric};
use interpreter::value::Value;

const INT_LIMIT: f64 = 9_223_372_036_854_775_808.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Mixed,
    Bool,
    Int,
    Text,
    Array,
    Callback,
    Object,
    Number,
    NumberOrText,
    ArrayOrObject,
    Class,
    ClassName,
}

#[derive(Clone, Copy)]
pub struct Type {
    kind: Kind,
    has_null: bool,
}

impl Type {
    pub fn read(text: &str) -> Self {
        let kind = match text.trim_start_matches('?') {
            "mixed" => Kind::Mixed,
            "bool" => Kind::Bool,
            "int" => Kind::Int,
            "string" => Kind::Text,
            "array" => Kind::Array,
            "callable" => Kind::Callback,
            "object" => Kind::Object,
            "int|float" => Kind::Number,
            "string|int|float" => Kind::NumberOrText,
            "array|object" => Kind::ArrayOrObject,
            "class" => Kind::Class,
            "class_name" => Kind::ClassName,
            other => unreachable!("no type {other}"),
        };

        Self { kind, has_null: text.starts_with('?') }
    }

    fn text(self) -> String {
        let name = match self.kind {
            Kind::Bool => "bool",
            Kind::Int => "int",
            Kind::Text => "string",
            Kind::Object => "object",
            Kind::Number => "int|float",
            Kind::NumberOrText => "string|int|float",
            Kind::Array | Kind::ArrayOrObject => "array",
            Kind::Mixed | Kind::Callback | Kind::Class | Kind::ClassName => "mixed",
        };

        format!("{}{name}", if self.has_null { "?" } else { "" })
    }
}

pub fn accepted(call: &mut Call, kind: Type, index: usize, value: Value) -> Result<Value, Stop> {
    if kind.has_null && value.is_null() {
        return Ok(value);
    }

    match (kind.kind, value) {
        (Kind::Mixed, value)
        | (Kind::Bool, value @ Value::Bool(_))
        | (Kind::Int | Kind::Number | Kind::NumberOrText, value @ Value::Int(_))
        | (Kind::Number | Kind::NumberOrText, value @ Value::Float(_))
        | (Kind::Text | Kind::NumberOrText, value @ Value::Text(_))
        | (Kind::Array | Kind::ArrayOrObject, value @ Value::Array(_))
        | (Kind::Object | Kind::ArrayOrObject, value @ Value::Object(_)) => Ok(value),
        (Kind::Callback, value) => callback::checked(call, index, value, kind.has_null),
        (Kind::Class, value) => class(call, index, value),
        (Kind::ClassName, value) => class_name(call, index, value),
        (Kind::Array | Kind::ArrayOrObject | Kind::Object, value) => Err(refused(call, kind, index, &value)),
        (_, value) if call.machine.is_strict() => Err(refused(call, kind, index, &value)),
        (_, Value::Null) => {
            let message = format!("Passing null to parameter #{} (${}) of type {} is deprecated", index + 1, call.parameters[index].name, kind.text());
            call.notice(Level::Deprecated, &message)?;
            Ok(empty(kind.kind))
        }
        (_, value) => converted(call, kind, index, value),
    }
}

fn converted(call: &mut Call, kind: Type, index: usize, value: Value) -> Result<Value, Stop> {
    let result = match (kind.kind, &value) {
        (Kind::Bool, Value::Int(_) | Value::Float(_) | Value::Text(_)) => Some(Value::Bool(is_true(&value))),
        (Kind::Int | Kind::Number | Kind::NumberOrText, Value::Bool(flag)) => Some(Value::Int(i64::from(*flag))),
        (Kind::Int, Value::Float(number)) => int(call, *number, &format!("float {}", exact_text(*number)))?,
        (Kind::Int, Value::Text(text)) => match whole_number(text) {
            Some(Value::Float(number)) => int(call, number, &format!("float-string \"{}\"", lossy(text)))?,
            other => other,
        },
        (Kind::Number, Value::Text(text)) => whole_number(text),
        (Kind::Text, Value::Bool(_) | Value::Int(_) | Value::Float(_)) => Some(Value::Text(call.machine.text(&value)?)),
        (Kind::Text | Kind::NumberOrText, Value::Object(object)) if call.machine.is_a(&object.class.name.clone(), "Stringable")? => {
            Some(Value::Text(call.machine.text(&value)?))
        }
        _ => None,
    };

    result.ok_or_else(|| refused(call, kind, index, &value))
}

pub fn whole_number(text: &[u8]) -> Option<Value> {
    numeric(text).filter(|(_, is_followed)| !is_followed).map(|(number, _)| number)
}

fn int(call: &mut Call, number: f64, source: &str) -> Result<Option<Value>, Stop> {
    if !(-INT_LIMIT..INT_LIMIT).contains(&number) {
        return Ok(None);
    }
    if number.fract() != 0.0 {
        call.machine.notice(Level::Deprecated, &format!("Implicit conversion from {source} to int loses precision"))?;
    }

    Ok(Some(Value::Int(number as i64)))
}

fn class(call: &mut Call, index: usize, value: Value) -> Result<Value, Stop> {
    let name = match &value {
        Value::Object(object) => return Ok(Value::from(&*object.class.name)),
        Value::Text(name) => lossy(name),
        _ => String::new(),
    };
    if !name.is_empty()
        && let Some(class) = call.machine.class(&name, true)?
    {
        return Ok(Value::from(&*class.name));
    }

    Err(call.argument_error("TypeError", index, &format!("must be an object or a valid class name, {} given", given(&value))))
}

fn class_name(call: &mut Call, index: usize, value: Value) -> Result<Value, Stop> {
    let name = lossy(&call.machine.text(&value)?);
    let class = if name.is_empty() { None } else { call.machine.class(&name, true)? };

    match class {
        Some(class) => Ok(Value::from(&*class.name)),
        None => Err(call.argument_error("TypeError", index, &format!("must be a valid class name, {name} given"))),
    }
}

fn refused(call: &mut Call, kind: Type, index: usize, value: &Value) -> Stop {
    if let Value::Unknown(value) = value {
        return super::call::unknown(value);
    }

    call.argument_error("TypeError", index, &format!("must be of type {}, {} given", kind.text(), given(value)))
}

fn empty(kind: Kind) -> Value {
    match kind {
        Kind::Bool => Value::Bool(false),
        Kind::Int | Kind::Number | Kind::NumberOrText => Value::Int(0),
        _ => Value::from(""),
    }
}

pub fn is_true(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Int(number) => *number != 0,
        Value::Float(number) => *number != 0.0,
        Value::Text(text) => !matches!(&**text, b"" | b"0"),
        Value::Array(array) => !array.items.is_empty(),
        Value::Object(_) | Value::Unknown(_) => true,
    }
}

pub fn wrapped(number: f64) -> i64 {
    if number.is_finite() { (number % 18_446_744_073_709_551_616.0) as i128 as i64 } else { 0 }
}
