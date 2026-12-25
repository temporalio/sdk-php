use super::Entry;
use super::call::{Call, shown, unknown};
use super::export::with_fraction;
use interpreter::host::{Frame, Machine, Stop};
use interpreter::number::echo_text;
use interpreter::value::{Array, Key, Slot, Value};

pub const FUNCTIONS: &[Entry] = &[
    ("debug_backtrace(int $options = DEBUG_BACKTRACE_PROVIDE_OBJECT, int $limit = 0)", debug_backtrace),
    ("debug_print_backtrace(int $options = 0, int $limit = 0)", debug_print_backtrace),
];

const PROVIDE_OBJECT: i64 = 1;
const IGNORE_ARGUMENTS: i64 = 2;
const MOST_SHOWN: usize = 15;

fn frames(call: &mut Call) -> Vec<Frame> {
    let limit = match call.int(1).unwrap_or(0) {
        0 => usize::MAX,
        limit => usize::try_from(limit).unwrap_or(0),
    };

    call.machine.frames().into_iter().take(limit).collect()
}

fn debug_backtrace(call: &mut Call) -> Result<Value, Stop> {
    let options = call.int(0).unwrap_or(PROVIDE_OBJECT);
    let mut trace = Array::default();
    for frame in frames(call) {
        trace.push(Slot::Value(described(frame, options)?));
    }

    Ok(trace.into())
}

fn described(frame: Frame, options: i64) -> Result<Value, Stop> {
    let mut result = Array::default();
    let mut add = |name: &str, value: Option<Value>| {
        if let Some(value) = value {
            result.insert(Key::Text(name.as_bytes().into()), Slot::Value(value));
        }
    };
    let function = frame.function.ok_or_else(|| Stop::Unknown("a frame without a function in the trace".into()))?;
    let has_arguments = &*function != "eval";
    let operator = frame.class.as_ref().map(|_| if frame.object.is_some() { "->" } else { "::" });
    add("file", frame.file.map(|file| Value::from(&*file)));
    add("line", frame.line.map(|line| Value::Int(i64::from(line))));
    add("function", Some(Value::from(&*function)));
    add("class", frame.class.map(|class| Value::from(&*class)));
    add("object", frame.object.filter(|_| options & PROVIDE_OBJECT != 0));
    add("type", operator.map(Value::from));
    if options & IGNORE_ARGUMENTS == 0 && has_arguments {
        let mut arguments = Array::default();
        for (name, value) in frame.arguments {
            match name {
                Some(name) => arguments.insert(Key::Text(name.as_bytes().into()), Slot::Value(value)),
                None => {
                    arguments.push(Slot::Value(value));
                }
            }
        }
        add("args", Some(arguments.into()));
    }

    Ok(result.into())
}

fn debug_print_backtrace(call: &mut Call) -> Result<Value, Stop> {
    let has_arguments = call.int(0).unwrap_or(0) & IGNORE_ARGUMENTS == 0;
    let mut text = vec![];
    for (index, frame) in frames(call).into_iter().enumerate() {
        line(call.machine, index, &frame, has_arguments, &mut text)?;
    }
    call.machine.print(&text)?;

    Ok(Value::Null)
}

fn line(machine: &mut dyn Machine, index: usize, frame: &Frame, has_arguments: bool, text: &mut Vec<u8>) -> Result<(), Stop> {
    let place = match (&frame.file, frame.line) {
        (Some(file), Some(line)) => format!("{file}({line})"),
        _ => "[internal function]".into(),
    };
    let class = frame.class.as_ref().map(|class| format!("{}{}", shown(class), if frame.object.is_some() { "->" } else { "::" })).unwrap_or_default();
    let function = frame.function.as_deref().ok_or_else(|| Stop::Unknown("a frame without a function in the trace".into()))?;
    text.extend_from_slice(format!("#{index} {place}: {class}{function}(").as_bytes());
    let arguments = if has_arguments { &frame.arguments[..] } else { &[] };
    for (position, (name, value)) in arguments.iter().enumerate() {
        if position > 0 {
            text.extend_from_slice(b", ");
        }
        if let Some(name) = name {
            text.extend_from_slice(format!("{name}: ").as_bytes());
        }
        text.extend_from_slice(argument(machine, value)?.as_bytes());
    }
    text.extend_from_slice(b")\n");

    Ok(())
}

fn argument(machine: &mut dyn Machine, value: &Value) -> Result<String, Stop> {
    Ok(match value {
        Value::Null => "NULL".into(),
        Value::Bool(flag) => flag.to_string(),
        Value::Int(number) => number.to_string(),
        Value::Float(number) => with_fraction(*number, &echo_text(*number)),
        Value::Text(text) => format!("'{}{}'", escaped(&text[..text.len().min(MOST_SHOWN)]), if text.len() > MOST_SHOWN { "..." } else { "" }),
        Value::Array(_) => "Array".into(),
        Value::Object(object) => match machine.object(object)?.case {
            Some(case) => format!("{}::{case}", object.class.name),
            None => format!("Object({})", shown(&object.class.name)),
        },
        Value::Unknown(reason) => return Err(unknown(reason)),
    })
}

fn escaped(text: &[u8]) -> String {
    text.iter()
        .map(|byte| match byte {
            b'\n' => "\\n".into(),
            b'\r' => "\\r".into(),
            b'\t' => "\\t".into(),
            0x0c => "\\f".into(),
            0x0b => "\\v".into(),
            0x1b => "\\e".into(),
            b'\\' => "\\\\".into(),
            b' '..=b'~' => char::from(*byte).to_string(),
            byte => format!("\\x{byte:02X}"),
        })
        .collect()
}
