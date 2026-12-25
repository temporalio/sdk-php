use super::Entry;
use super::call::Call;
use super::weak::{is_true, wrapped};
use interpreter::host::{Level, Machine, Stop};
use interpreter::number::{general, numeric};
use interpreter::value::Value;

pub const FUNCTIONS: &[Entry] = &[("printf(string $format, mixed ...$values)", printf), ("sprintf(string $format, mixed ...$values)", sprintf)];

const MOST_DIGITS: i64 = 53;
const LARGEST: i64 = i32::MAX as i64;

fn sprintf(call: &mut Call) -> Result<Value, Stop> {
    Ok(Value::Text(formatted(call)?.into()))
}

fn printf(call: &mut Call) -> Result<Value, Stop> {
    let text = formatted(call)?;
    call.machine.print(&text)?;

    Ok(Value::Int(text.len() as i64))
}

struct Layout {
    width: usize,
    is_left: bool,
    padding: u8,
    has_plus: bool,
    precision: Option<i64>,
}

struct Reader {
    format: Vec<u8>,
    place: usize,
    next: usize,
    missing: Option<usize>,
}

impl Reader {
    fn byte(&self) -> u8 {
        self.format.get(self.place).copied().unwrap_or(0)
    }

    fn number(&mut self) -> i64 {
        let digits = self.format[self.place..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        let text = std::str::from_utf8(&self.format[self.place..self.place + digits]).unwrap();
        self.place += digits;

        text.parse().unwrap_or(LARGEST)
    }

    fn chosen(&mut self, call: &mut Call) -> Result<Option<usize>, Stop> {
        let start = self.place;
        if self.format[start.min(self.format.len())..].iter().find(|byte| !byte.is_ascii_digit()) != Some(&b'$') {
            return Ok(None);
        }
        let number = self.number();
        if number <= 0 || number >= LARGEST {
            return Err(value_error(call, &format!("Argument number specifier must be greater than zero and less than {LARGEST}")));
        }
        self.place += 1;

        Ok(Some(number as usize - 1))
    }

    fn argument(&mut self, chosen: Option<usize>, values: &[Value]) -> Option<Value> {
        let index = chosen.unwrap_or_else(|| {
            self.next += 1;
            self.next - 1
        });
        if index >= values.len() {
            self.missing = self.missing.max(Some(index));
        }

        values.get(index).cloned()
    }

    fn starred(&mut self, call: &mut Call, values: &[Value]) -> Result<Option<Value>, Stop> {
        self.place += 1;
        let chosen = self.chosen(call)?;

        Ok(self.argument(chosen, values))
    }
}

fn value_error(call: &mut Call, message: &str) -> Stop {
    call.machine.raise("ValueError", message)
}

fn formatted(call: &mut Call) -> Result<Vec<u8>, Stop> {
    let values = call.rest(1);
    let mut reader = Reader { format: call.bytes(0).to_vec(), place: 0, next: 0, missing: None };
    let mut text = vec![];
    while reader.place < reader.format.len() {
        let byte = reader.byte();
        reader.place += 1;
        if byte != b'%' {
            text.push(byte);
        } else if reader.byte() == b'%' {
            text.push(b'%');
            reader.place += 1;
        } else {
            directive(call, &mut reader, &values, &mut text)?;
        }
    }
    if let Some(missing) = reader.missing {
        return Err(call.machine.raise("ArgumentCountError", &format!("{} arguments are required, {} given", missing + 2, values.len() + 1)));
    }

    Ok(text)
}

fn directive(call: &mut Call, reader: &mut Reader, values: &[Value], text: &mut Vec<u8>) -> Result<(), Stop> {
    let mut layout = Layout { width: 0, is_left: false, padding: b' ', has_plus: false, precision: None };
    let mut chosen = None;
    if !reader.byte().is_ascii_alphabetic() {
        chosen = reader.chosen(call)?;
        flags(call, reader, &mut layout)?;
        if !width(call, reader, values, &mut layout)? || !precision(call, reader, values, &mut layout)? {
            return Ok(());
        }
    }
    if reader.byte() == b'l' {
        reader.place += 1;
    }
    let Some(value) = reader.argument(chosen, values) else { return Ok(()) };
    let kind = reader.byte();
    if layout.precision == Some(-1) && !b"gGhH".contains(&kind) {
        return Err(value_error(call, "Precision -1 is only supported for %g, %G, %h and %H"));
    }
    let is_end = reader.place >= reader.format.len();
    reader.place += 1;

    match kind {
        b's' => {
            let content = call.machine.text(&value)?;
            let length = layout.precision.map_or(content.len(), |precision| content.len().min(precision as usize));
            layout.has_plus = false;
            layout.append(text, &content[..length], false);
        }
        b'd' => {
            let number = int(call.machine, &value)?;
            let sign = if layout.has_plus && number >= 0 { "+" } else { "" };
            layout.whole().append(text, format!("{sign}{number}").as_bytes(), number < 0);
        }
        b'u' => {
            layout.has_plus = false;
            let number = int(call.machine, &value)? as u64;
            layout.whole().append(text, number.to_string().as_bytes(), false);
        }
        b'e' | b'E' | b'f' | b'F' | b'g' | b'G' | b'h' | b'H' => double(call, &layout, &value, kind, text)?,
        b'c' => text.push(int(call.machine, &value)? as u8),
        b'o' | b'x' | b'X' | b'b' => {
            let number = int(call.machine, &value)? as u64;
            let digits = match kind {
                b'o' => format!("{number:o}"),
                b'x' => format!("{number:x}"),
                b'X' => format!("{number:X}"),
                _ => format!("{number:b}"),
            };
            let length = if layout.precision.is_some() { 0 } else { digits.len() };
            layout.has_plus = false;
            layout.append(text, &digits.as_bytes()[..length], false);
        }
        b'%' => text.push(b'%'),
        _ if is_end => return Err(value_error(call, "Missing format specifier at end of string")),
        other => {
            let shown = String::from_utf8_lossy(&[other]).into_owned();
            return Err(value_error(call, &format!("Unknown format specifier \"{shown}\"")));
        }
    }

    Ok(())
}

fn flags(call: &mut Call, reader: &mut Reader, layout: &mut Layout) -> Result<(), Stop> {
    loop {
        match reader.byte() {
            padding @ (b' ' | b'0') => layout.padding = padding,
            b'-' => layout.is_left = true,
            b'+' => layout.has_plus = true,
            b'\'' if reader.place + 1 < reader.format.len() => {
                reader.place += 1;
                layout.padding = reader.byte();
            }
            b'\'' => return Err(value_error(call, "Missing padding character")),
            _ => return Ok(()),
        }
        reader.place += 1;
    }
}

fn width(call: &mut Call, reader: &mut Reader, values: &[Value], layout: &mut Layout) -> Result<bool, Stop> {
    let limits = format!("Width must be greater than zero and less than {LARGEST}");
    let width = match reader.byte() {
        b'*' => match reader.starred(call, values)? {
            None => return Ok(false),
            Some(Value::Int(width @ 0..=LARGEST)) => width,
            Some(Value::Int(_)) => return Err(value_error(call, &limits)),
            Some(_) => return Err(value_error(call, "Width must be an integer")),
        },
        b'0'..=b'9' => match reader.number() {
            width if width < LARGEST => width,
            _ => return Err(value_error(call, &limits)),
        },
        _ => 0,
    };
    layout.width = width as usize;

    Ok(true)
}

fn precision(call: &mut Call, reader: &mut Reader, values: &[Value], layout: &mut Layout) -> Result<bool, Stop> {
    if reader.byte() != b'.' {
        return Ok(true);
    }
    reader.place += 1;
    layout.precision = match reader.byte() {
        b'*' => match reader.starred(call, values)? {
            None => return Ok(false),
            Some(Value::Int(precision @ -1..=LARGEST)) => Some(precision),
            Some(Value::Int(_)) => return Err(value_error(call, &format!("Precision must be between -1 and {LARGEST}"))),
            Some(_) => return Err(value_error(call, "Precision must be an integer")),
        },
        b'0'..=b'9' => match reader.number() {
            precision if precision < LARGEST => Some(precision),
            _ => return Err(value_error(call, &format!("Precision must be greater than zero and less than {LARGEST}"))),
        },
        _ => None,
    };

    Ok(true)
}

fn double(call: &mut Call, layout: &Layout, value: &Value, kind: u8, text: &mut Vec<u8>) -> Result<(), Stop> {
    let number = float(call.machine, value)?;
    let mut precision = layout.precision.unwrap_or(6);
    if precision > MOST_DIGITS {
        call.notice(Level::Notice, &format!("Requested precision of {precision} digits was truncated to PHP maximum of {MOST_DIGITS} digits"))?;
        precision = MOST_DIGITS;
    }
    if number.is_nan() {
        layout.special(text, b"NaN", false);
        return Ok(());
    }
    if number.is_infinite() {
        layout.special(text, if number < 0.0 { b"-INF" } else { b"INF" }, number < 0.0);
        return Ok(());
    }
    let digits = match kind {
        b'f' | b'F' => format!("{:.*}", precision as usize, number),
        b'e' | b'E' => {
            let written = format!("{:.*e}", precision as usize, number);
            let (mantissa, exponent) = written.split_once('e').unwrap();
            format!("{mantissa}{}{:+}", kind as char, exponent.parse::<i32>().unwrap())
        }
        _ => general(number, usize::try_from(precision).ok().map(|digits| digits.max(1)), if kind.is_ascii_uppercase() { 'E' } else { 'e' }),
    };
    let is_negative = digits.starts_with('-');
    let sign = if layout.has_plus && !is_negative { "+" } else { "" };
    layout.append(text, format!("{sign}{digits}").as_bytes(), is_negative);

    Ok(())
}

impl Layout {
    fn whole(&mut self) -> &Self {
        if self.is_left && self.padding == b'0' {
            self.padding = b' ';
        }

        self
    }

    fn special(&self, text: &mut Vec<u8>, content: &[u8], is_negative: bool) {
        Self { width: 0, ..*self }.append(text, content, is_negative);
    }

    fn append(&self, text: &mut Vec<u8>, content: &[u8], is_negative: bool) {
        let fill = std::iter::repeat_n(self.padding, self.width.saturating_sub(content.len()));
        if self.is_left {
            text.extend_from_slice(content);
            text.extend(fill);
            return;
        }
        let has_sign = (is_negative || self.has_plus) && self.padding == b'0';
        let (sign, digits) = content.split_at(usize::from(has_sign && !content.is_empty()));
        text.extend_from_slice(match (sign, is_negative) {
            ([], _) => b"",
            (_, true) => b"-",
            (_, false) => b"+",
        });
        text.extend(fill);
        text.extend_from_slice(digits);
    }
}

fn int(machine: &mut dyn Machine, value: &Value) -> Result<i64, Stop> {
    Ok(match value {
        Value::Int(number) => *number,
        Value::Float(number) => wrapped(*number),
        Value::Text(text) => match numeric(text) {
            Some((Value::Int(number), _)) => number,
            Some((Value::Float(number), _)) if number.is_finite() => number as i64,
            _ => 0,
        },
        Value::Object(object) => {
            machine.notice(Level::Warning, &format!("Object of class {} could not be converted to int", object.class.name))?;
            1
        }
        value => i64::from(is_true(value)),
    })
}

fn float(machine: &mut dyn Machine, value: &Value) -> Result<f64, Stop> {
    Ok(match value {
        Value::Int(number) => *number as f64,
        Value::Float(number) => *number,
        Value::Text(text) => match numeric(text) {
            Some((Value::Int(0), _)) if text.trim_ascii_start().starts_with(b"-") => -0.0,
            Some((Value::Int(number), _)) => number as f64,
            Some((Value::Float(number), _)) => number,
            _ => 0.0,
        },
        Value::Object(object) => {
            machine.notice(Level::Warning, &format!("Object of class {} could not be converted to float", object.class.name))?;
            1.0
        }
        value => f64::from(u8::from(is_true(value))),
    })
}
