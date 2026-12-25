use super::Entry;
use super::call::Call;
use interpreter::host::Stop;
use interpreter::value::{Array, Key, Slot, Value};

pub const FUNCTIONS: &[Entry] = &[
    ("array_push(array &$array, mixed ...$values)", array_push),
    ("array_pop(array &$array)", array_pop),
    ("array_shift(array &$array)", array_shift),
    ("array_unshift(array &$array, mixed ...$values)", array_unshift),
];

fn array_push(call: &mut Call) -> Result<Value, Stop> {
    let values = call.rest(1);
    if values.is_empty() {
        return Ok(Value::Int(call.array(0).items.len() as i64));
    }
    let (count, is_complete) = call.change(0, |array| {
        let is_complete = values.into_iter().all(|value| array.push(Slot::Value(value)));
        (array.items.len(), is_complete)
    });
    if !is_complete {
        return Err(call.machine.raise("Error", "Cannot add element to the array as the next element is already occupied"));
    }

    Ok(Value::Int(count as i64))
}

fn array_pop(call: &mut Call) -> Result<Value, Stop> {
    if call.array(0).items.is_empty() {
        return Ok(Value::Null);
    }

    Ok(call.change(0, |array| {
        let (key, slot) = array.items.pop().unwrap();
        if let Key::Int(number) = key {
            array.is_full = false;
            if array.next.is_some_and(|next| next.wrapping_sub(1) == number) {
                array.next = Some(number);
            }
        }
        array.position = 0;

        slot.value()
    }))
}

fn array_shift(call: &mut Call) -> Result<Value, Stop> {
    if call.array(0).items.is_empty() {
        return Ok(Value::Null);
    }

    Ok(call.change(0, |array| {
        let (_, first) = array.items.shift_remove_index(0).unwrap();
        *array = numbered(std::mem::take(array), vec![]);

        first.value()
    }))
}

fn array_unshift(call: &mut Call) -> Result<Value, Stop> {
    let values = call.rest(1);

    Ok(Value::Int(call.change(0, |array| {
        *array = numbered(std::mem::take(array), values);

        array.items.len() as i64
    })))
}

fn numbered(array: Array, before: Vec<Value>) -> Array {
    let mut result: Array = before.into_iter().collect();
    for (key, slot) in array.items {
        match key {
            Key::Int(_) => {
                result.push(slot);
            }
            key => result.insert(key, slot),
        }
    }
    result.next = result.next.or(Some(0));

    result
}
