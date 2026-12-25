use super::Entry;
use super::call::Call;
use interpreter::host::Stop;
use interpreter::value::Value;

pub const FUNCTIONS: &[Entry] = &[
    ("strlen(string $string)", |call| Ok(Value::Int(call.bytes(0).len() as i64))),
    ("strtoupper(string $string)", |call| Ok(Value::Text(call.bytes(0).to_ascii_uppercase().into()))),
    ("chr(int $codepoint)", |call| Ok(Value::Text([call.int(0).unwrap_or(0) as u8].into()))),
    ("ord(string $character)", |call| Ok(Value::Int(i64::from(call.bytes(0).first().copied().unwrap_or(0))))),
    ("str_repeat(string $string, int $times)", str_repeat),
];

const MOST_BYTES: usize = 128 << 20;

fn str_repeat(call: &mut Call) -> Result<Value, Stop> {
    let (text, times) = (call.bytes(0), call.int(1).unwrap_or(0));
    let Ok(times) = usize::try_from(times) else {
        return Err(call.value_error(1, "must be greater than or equal to 0"));
    };
    if text.len().saturating_mul(times) > MOST_BYTES {
        return Err(Stop::Unknown("str_repeat() needs more than the memory limit".into()));
    }

    Ok(Value::Text(text.repeat(times).into()))
}
