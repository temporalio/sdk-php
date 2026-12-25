use super::Entry;
use super::call::Call;
use interpreter::host::Stop;
use interpreter::value::Value;

pub const FUNCTIONS: &[Entry] = &[
    ("gettype(mixed $value)", gettype),
    ("is_null(mixed $value)", |call| Ok(Value::Bool(call.value(0).is_null()))),
    ("is_array(mixed $value)", |call| Ok(Value::Bool(matches!(call.value(0), Value::Array(_))))),
];

fn gettype(call: &mut Call) -> Result<Value, Stop> {
    Ok(Value::from(match call.value(0) {
        Value::Null => "NULL",
        Value::Bool(_) => "boolean",
        Value::Int(_) => "integer",
        Value::Float(_) => "double",
        value => value.kind(),
    }))
}
