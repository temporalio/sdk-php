use super::Entry;
use super::call::Call;
use interpreter::host::Stop;
use interpreter::value::{Array, Key, Value};

pub const FUNCTIONS: &[Entry] = &[
    ("func_get_args()", |call| Ok(arguments(call, "cannot be called from the global scope")?.into_iter().collect::<Array>().into())),
    ("func_num_args()", |call| Ok(Value::Int(arguments(call, "must be called from a function context")?.len() as i64))),
    ("func_get_arg(int $position)", func_get_arg),
    ("get_defined_vars()", get_defined_vars),
];

fn arguments(call: &mut Call, refusal: &str) -> Result<Vec<Value>, Stop> {
    let frame = call.machine.frames().into_iter().next().filter(|frame| frame.function.is_some());
    let Some(frame) = frame else {
        return Err(call.machine.raise("Error", &format!("{}() {refusal}", call.name)));
    };

    Ok(frame.arguments.into_iter().filter(|(name, _)| name.is_none()).map(|(_, value)| value).collect())
}

fn func_get_arg(call: &mut Call) -> Result<Value, Stop> {
    let Ok(position) = usize::try_from(call.int(0).unwrap_or(0)) else {
        return Err(call.value_error(0, "must be greater than or equal to 0"));
    };
    let mut values = arguments(call, "cannot be called from the global scope")?;
    if position >= values.len() {
        return Err(call.value_error(0, "must be less than the number of the arguments passed to the currently executed function"));
    }

    Ok(values.swap_remove(position))
}

fn get_defined_vars(call: &mut Call) -> Result<Value, Stop> {
    let mut result = Array::default();
    for (name, slot) in call.machine.variables()? {
        result.insert(Key::text(name.as_bytes()), slot);
    }

    Ok(result.into())
}
