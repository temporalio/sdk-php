use super::Entry;
use super::call::Call;
use interpreter::host::Stop;
use interpreter::value::{Array, Slot, Value};
use std::rc::Rc;

pub const FUNCTIONS: &[Entry] = &[("reset(array|object &$array)", reset), ("current(array|object $array)", current), ("key(array|object $array)", key)];

fn reset(call: &mut Call) -> Result<Value, Stop> {
    if array(call)?.position != 0 {
        call.change(0, |array| array.position = 0);
    }

    current(call)
}

fn current(call: &mut Call) -> Result<Value, Stop> {
    let array = array(call)?;

    Ok(array.items.get_index(array.position).map_or(Value::Bool(false), |(_, slot)| Slot::value(slot)))
}

fn key(call: &mut Call) -> Result<Value, Stop> {
    let array = array(call)?;

    Ok(array.items.get_index(array.position).map_or(Value::Null, |(key, _)| key.value()))
}

fn array(call: &mut Call) -> Result<Rc<Array>, Stop> {
    match call.value(0) {
        Value::Array(array) => Ok(array),
        _ => Err(Stop::Unknown(format!("{}() of an object", call.name))),
    }
}
