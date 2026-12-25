use super::Entry;
use super::call::{Call, given};
use interpreter::host::{Level, Stop};
use interpreter::value::{Array, Value};
use std::rc::Rc;

pub const FUNCTIONS: &[Entry] = &[("count(mixed $value, int $mode = COUNT_NORMAL)", count)];

const RECURSIVE: i64 = 1;

fn count(call: &mut Call) -> Result<Value, Stop> {
    let mode = call.int(1).unwrap_or(0);
    if !(0..=RECURSIVE).contains(&mode) {
        return Err(call.value_error(1, "must be either COUNT_NORMAL or COUNT_RECURSIVE"));
    }

    match call.value(0) {
        Value::Array(array) if mode == RECURSIVE => Ok(Value::Int(recursive(call, &array, &mut vec![])?)),
        Value::Array(array) => Ok(Value::Int(array.items.len() as i64)),
        Value::Object(object) if call.machine.is_a(&object.class.name.clone(), "Countable")? => {
            let method = [Value::Object(object), Value::from("count")].into_iter().collect::<Array>();
            call.machine.call(&method.into(), vec![])
        }
        value => Err(call.argument_error("TypeError", 0, &format!("must be of type Countable|array, {} given", given(&value)))),
    }
}

fn recursive(call: &mut Call, array: &Rc<Array>, open: &mut Vec<*const Array>) -> Result<i64, Stop> {
    if open.contains(&Rc::as_ptr(array)) {
        call.notice(Level::Warning, "Recursion detected")?;
        return Ok(0);
    }
    open.push(Rc::as_ptr(array));
    let mut total = array.items.len() as i64;
    for slot in array.items.values() {
        if let Value::Array(inner) = slot.value() {
            total += recursive(call, &inner, open)?;
        }
    }
    open.pop();

    Ok(total)
}
