use super::Entry;
use super::call::{Call, unknown};
use super::weak::wrapped;
use interpreter::host::{Level, Stop};
use interpreter::number::exact_text;
use interpreter::value::{Array, Key, Value};

pub const FUNCTIONS: &[Entry] = &[
    ("array_key_exists(mixed $key, array $array)", array_key_exists),
    ("array_slice(array $array, int $offset, ?int $length = null, bool $preserve_keys = false)", array_slice),
];

fn array_key_exists(call: &mut Call) -> Result<Value, Stop> {
    let key = match call.value(0) {
        Value::Null => Key::Text([].into()),
        Value::Bool(flag) => Key::Int(i64::from(flag)),
        Value::Int(number) => Key::Int(number),
        Value::Float(number) => {
            if wrapped(number) as f64 != number {
                call.machine.notice(Level::Deprecated, &format!("Implicit conversion from float {} to int loses precision", exact_text(number)))?;
            }
            Key::Int(wrapped(number))
        }
        Value::Text(text) => Key::text(&text),
        Value::Unknown(reason) => return Err(unknown(&reason)),
        value => return Err(call.machine.raise("TypeError", &format!("Cannot access offset of type {} on array", value.type_name()))),
    };

    Ok(Value::Bool(call.array(1).items.contains_key(&key)))
}

fn array_slice(call: &mut Call) -> Result<Value, Stop> {
    let array = call.array(0);
    let count = array.items.len() as i64;
    let offset = call.int(1).unwrap_or(0);
    if offset > count {
        return Ok(Array::default().into());
    }
    let start = if offset < 0 { offset.saturating_add(count).max(0) } else { offset };
    let length = match call.int(2) {
        None => count - start,
        Some(length) if length < 0 => (count - start).saturating_add(length),
        Some(length) => length.min(count - start),
    };
    let keeps_keys = call.flag(3) == Some(true);
    let mut result = Array::default();
    for (key, slot) in array.items.iter().skip(start as usize).take(length.max(0) as usize) {
        match key {
            Key::Int(_) if !keeps_keys => {
                result.push(slot.clone());
            }
            key => result.insert(key.clone(), slot.clone()),
        }
    }

    Ok(result.into())
}
