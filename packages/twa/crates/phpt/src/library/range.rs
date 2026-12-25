use super::Entry;
use super::call::Call;
use super::weak::{whole_number, wrapped};
use interpreter::host::{Level, Stop};
use interpreter::value::{Array, Value};

pub const FUNCTIONS: &[Entry] = &[("range(string|int|float $start, string|int|float $end, int|float $step = 1)", range)];

const MOST_ITEMS: u64 = 0x4000_0000;
const MOST_ITEMS_HERE: u64 = 10_000_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Int,
    Float,
    Symbol,
    Digit,
}

#[derive(Clone, Copy)]
struct End {
    kind: Kind,
    int: i64,
    float: f64,
    symbol: u8,
}

struct Step {
    int: i64,
    float: f64,
    is_float: bool,
    is_negative: bool,
}

fn range(call: &mut Call) -> Result<Value, Stop> {
    let step = step(call)?;
    let mut start = end(call, 0)?;
    let mut end = end(call, 1)?;
    let is_symbol = |kind| matches!(kind, Kind::Symbol | Kind::Digit);
    match (is_symbol(start.kind), is_symbol(end.kind)) {
        (true, true) if step.is_float => {
            if start.kind == Kind::Symbol || end.kind == Kind::Symbol {
                call.notice(Level::Warning, "Argument #3 ($step) must be of type int when generating an array of characters, inputs converted to 0")?;
            }
            (start.kind, end.kind) = (Kind::Int, Kind::Int);
        }
        (true, true) => return symbols(call, start.symbol, end.symbol, &step),
        (false, true) => {
            if end.kind == Kind::Symbol {
                call.notice(
                    Level::Warning,
                    "Argument #1 ($start) must be a single byte string if argument #2 ($end) is a single byte string, argument #2 ($end) converted to 0",
                )?;
            }
            end.kind = Kind::Int;
        }
        (true, false) => {
            if start.kind == Kind::Symbol {
                call.notice(
                    Level::Warning,
                    "Argument #2 ($end) must be a single byte string if argument #1 ($start) is a single byte string, argument #1 ($start) converted to 0",
                )?;
            }
            start.kind = Kind::Int;
        }
        (false, false) => {}
    }

    if start.kind == Kind::Float || end.kind == Kind::Float || step.is_float {
        floats(call, start.float, end.float, &step)
    } else {
        ints(call, start.int, end.int, &step)
    }
}

fn step(call: &mut Call) -> Result<Step, Stop> {
    let step = match call.value(2) {
        Value::Float(number) if !number.is_finite() => return Err(not_finite(call, 2, number)),
        Value::Float(number) => {
            let float = number.abs();
            let int = wrapped(float);
            Step { int, float, is_float: int as f64 != float, is_negative: number < 0.0 }
        }
        Value::Int(i64::MIN) => return Err(call.value_error(2, &format!("must be greater than {}", i64::MIN))),
        Value::Int(number) => Step { int: number.abs(), float: number.abs() as f64, is_float: false, is_negative: number < 0 },
        _ => Step { int: 1, float: 1.0, is_float: false, is_negative: false },
    };
    if step.float == 0.0 {
        return Err(call.value_error(2, "cannot be 0"));
    }

    Ok(step)
}

fn not_finite(call: &mut Call, index: usize, number: f64) -> Stop {
    let name = if number.is_nan() { "NAN" } else { "INF" };

    call.value_error(index, &format!("must be a finite number, {name} provided"))
}

fn end(call: &mut Call, index: usize) -> Result<End, Stop> {
    let whole = |int: i64, kind| End { kind, int, float: int as f64, symbol: 0 };
    let text = match call.value(index) {
        Value::Int(number) => return Ok(whole(number, Kind::Int)),
        Value::Float(number) => return float_end(call, index, number),
        Value::Text(text) => text,
        _ => return Ok(whole(0, Kind::Int)),
    };
    let argument = call.argument(index);
    if text.is_empty() {
        call.notice(Level::Warning, &format!("{argument} must not be empty, casted to 0"))?;
        return Ok(whole(0, Kind::Int));
    }
    if let Some(number) = whole_number(&text) {
        return match number {
            Value::Float(number) => float_end(call, index, number),
            Value::Int(number) => Ok(End { symbol: text[0], ..whole(number, if text.len() == 1 { Kind::Digit } else { Kind::Int }) }),
            _ => unreachable!("a number is an integer or a float"),
        };
    }
    if text.len() != 1 {
        call.notice(Level::Warning, &format!("{argument} must be a single byte, subsequent bytes are ignored"))?;
    }

    Ok(End { symbol: text[0], ..whole(0, Kind::Symbol) })
}

fn float_end(call: &mut Call, index: usize, number: f64) -> Result<End, Stop> {
    if !number.is_finite() {
        return Err(not_finite(call, index, number));
    }

    Ok(End { kind: Kind::Float, int: 0, float: number, symbol: 0 })
}

fn check(call: &mut Call, is_increasing: bool, is_short: bool, step: &Step) -> Result<(), Stop> {
    if is_increasing && step.is_negative {
        return Err(call.value_error(2, "must be greater than 0 for increasing ranges"));
    }
    if is_short {
        return Err(call.value_error(2, "must be less than the range spanned by argument #1 ($start) and argument #2 ($end)"));
    }

    Ok(())
}

fn symbols(call: &mut Call, start: u8, end: u8, step: &Step) -> Result<Value, Stop> {
    let text = |symbol: i64| Value::Text([symbol as u8].into());
    if start == end {
        return Ok([text(i64::from(start))].into_iter().collect::<Array>().into());
    }
    let distance = i64::from(start.abs_diff(end));
    check(call, end > start, distance < step.int, step)?;
    let sign = if end > start { step.int } else { -step.int };

    Ok((0..=distance / step.int).map(|index| text(i64::from(start) + index * sign)).collect::<Array>().into())
}

fn ints(call: &mut Call, start: i64, end: i64, step: &Step) -> Result<Value, Stop> {
    if start == end {
        return Ok([Value::Int(start)].into_iter().collect::<Array>().into());
    }
    let (distance, width) = (start.abs_diff(end), step.int as u64);
    check(call, end > start, distance < width, step)?;
    let count = distance / width;
    if count >= MOST_ITEMS - 1 {
        let (high, low) = (start.max(end), start.min(end));
        return Err(too_large(call, &format!("start={low} end={high} step={width}")));
    }
    limit(count)?;
    let sign = if end > start { step.int } else { step.int.wrapping_neg() };

    Ok((0..=count).map(|index| Value::Int(start.wrapping_add(sign.wrapping_mul(index as i64)))).collect::<Array>().into())
}

fn floats(call: &mut Call, start: f64, end: f64, step: &Step) -> Result<Value, Stop> {
    if start == end {
        return Ok([Value::Float(start)].into_iter().collect::<Array>().into());
    }
    let distance = (start - end).abs();
    check(call, end > start, distance < step.float, step)?;
    let count = distance / step.float + 1.0;
    if count >= MOST_ITEMS as f64 {
        let (high, low) = (start.max(end), start.min(end));
        return Err(too_large(call, &format!("start={low:.1} end={high:.1} step={:.1}", step.float)));
    }
    limit(count as u64)?;
    let sign = if end > start { step.float } else { -step.float };
    let is_inside = |number: &f64| if end > start { *number <= end } else { *number >= end };

    Ok((0..count.round() as u64).map(|index| start + index as f64 * sign).take_while(is_inside).map(Value::Float).collect::<Array>().into())
}

fn too_large(call: &mut Call, sizes: &str) -> Stop {
    call.machine.raise("ValueError", &format!("The supplied range exceeds the maximum array size: {sizes}"))
}

fn limit(count: u64) -> Result<(), Stop> {
    if count > MOST_ITEMS_HERE { Err(Stop::Unknown("range() needs more than the memory limit".into())) } else { Ok(()) }
}
