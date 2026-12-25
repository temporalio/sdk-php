use super::Entry;
use super::call::{Call, lossy};
use interpreter::host::Stop;
use interpreter::value::{Array, Key, Name, Slot, Value};

pub const FUNCTIONS: &[Entry] = &[
    ("call_user_func(callable $callback, mixed ...$args)", call_user_func),
    ("call_user_func_array(callable $callback, array $args)", call_user_func_array),
    ("is_callable(mixed $value, bool $syntax_only = false, mixed &$callable_name = null)", is_callable),
    ("array_map(?callable $callback, mixed $array, mixed ...$arrays)", array_map),
    ("spl_autoload_register(?callable $callback = null, bool $throw = true, bool $prepend = false)", spl_autoload_register),
];

fn call_user_func(call: &mut Call) -> Result<Value, Stop> {
    let arguments = positional(call.rest(1));

    call.machine.call(&call.value(0), arguments)
}

fn positional(values: Vec<Value>) -> Vec<(Option<Name>, Slot)> {
    values.into_iter().map(|value| (None, Slot::Value(value))).collect()
}

fn call_user_func_array(call: &mut Call) -> Result<Value, Stop> {
    let mut arguments = vec![];
    for (key, slot) in &call.array(1).items {
        let name = match key {
            Key::Text(name) => Some(Name::from(lossy(name))),
            Key::Int(_) if arguments.iter().any(|(name, _): &(Option<Name>, Slot)| name.is_some()) => {
                return Err(call.machine.raise("Error", "Cannot use positional argument after named argument"));
            }
            Key::Int(_) => None,
        };
        arguments.push((name, slot.clone()));
    }

    call.machine.call(&call.value(0), arguments)
}

fn is_callable(call: &mut Call) -> Result<Value, Stop> {
    let value = call.value(0);
    if call.arguments.len() > 2 {
        call.arguments[2] = Some(callable_name(call, &value)?);
    }
    if call.flag(1) != Some(true) {
        return Ok(Value::Bool(call.machine.is_callable(&value)?));
    }

    Ok(Value::Bool(match &value {
        Value::Text(_) => true,
        Value::Array(array) => {
            array.items.len() == 2
                && matches!((array.get(&Key::Int(0)), array.get(&Key::Int(1))), (Some(Value::Text(_) | Value::Object(_)), Some(Value::Text(_))))
        }
        value => call.machine.is_callable(value)?,
    }))
}

fn callable_name(call: &mut Call, value: &Value) -> Result<Value, Stop> {
    Ok(match value {
        Value::Array(array) => match (array.get(&Key::Int(0)), array.get(&Key::Int(1)), array.items.len()) {
            (Some(Value::Text(class)), Some(Value::Text(method)), 2) => Value::from(format!("{}::{}", lossy(&class), lossy(&method))),
            (Some(Value::Object(object)), Some(Value::Text(method)), 2) => Value::from(format!("{}::{}", object.class.name, lossy(&method))),
            _ => Value::from("Array"),
        },
        Value::Object(object) => Value::from(format!("{}::__invoke", object.class.name)),
        value => Value::Text(call.machine.text(value)?),
    })
}

fn array_map(call: &mut Call) -> Result<Value, Stop> {
    let mut arrays = vec![];
    for index in 1..call.arguments.len() {
        let Value::Array(array) = call.value(index) else {
            let message = format!("must be of type array, {} given", super::call::given(&call.value(index)));
            return Err(call.argument_error("TypeError", index, &message));
        };
        arrays.push(array);
    }
    let callback = call.value(0);
    if let [array] = arrays.as_slice() {
        if callback.is_null() || array.items.is_empty() {
            return Ok(Value::Array(array.clone()));
        }
        let mut result = Array::default();
        for (key, slot) in &array.items {
            result.insert(key.clone(), Slot::Value(call.machine.call(&callback, positional(vec![slot.value()]))?));
        }
        return Ok(result.into());
    }

    let longest = arrays.iter().map(|array| array.items.len()).max().unwrap_or(0);
    let mut result = Array::default();
    for index in 0..longest {
        let row = arrays.iter().map(|array| array.items.get_index(index).map_or(Slot::Value(Value::Null), |(_, slot)| slot.clone()));
        let item = if callback.is_null() {
            let mut items = Array::default();
            row.for_each(|slot| {
                items.push(slot);
            });
            items.into()
        } else {
            call.machine.call(&callback, row.map(|slot| (None, Slot::Value(slot.value()))).collect())?
        };
        result.push(Slot::Value(item));
    }

    Ok(result.into())
}

fn spl_autoload_register(call: &mut Call) -> Result<Value, Stop> {
    if call.flag(1) == Some(false) {
        call.notice(interpreter::host::Level::Notice, "Argument #2 ($do_throw) has been ignored, spl_autoload_register() will always throw")?;
    }
    let loader = call.value(0);
    if loader.is_null() {
        return Err(Stop::Unknown("spl_autoload_register() without a callback loads files".into()));
    }
    call.machine.add_loader(loader, call.flag(2) == Some(true))?;

    Ok(Value::Bool(true))
}
