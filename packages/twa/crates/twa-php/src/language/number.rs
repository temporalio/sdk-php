use twa_ir::graph::{Constant, Float};

const SPACES: &[u8] = b" \t\n\r\x0b\x0c";
const TOO_LARGE: f64 = 9.2e18;

pub struct Numeric {
    pub number: Constant,
    pub is_whole: bool,
}

pub fn numeric(text: &[u8]) -> Option<Numeric> {
    let start = text.iter().take_while(|byte| SPACES.contains(byte)).count();
    let text = &text[start..];
    let (length, is_float) = length(text)?;
    let digits = std::str::from_utf8(&text[..length]).ok()?;
    let is_whole = text[length..].iter().all(|byte| SPACES.contains(byte));
    let integer = (!is_float).then(|| digits.parse().ok()).flatten();
    let number = match integer {
        Some(integer) => Constant::Int(integer),
        None => float(digits.parse().ok()?),
    };

    Some(Numeric { number, is_whole })
}

fn length(text: &[u8]) -> Option<(usize, bool)> {
    let count = |from: usize| text[from.min(text.len())..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    let sign = usize::from(matches!(text.first(), Some(b'+' | b'-')));
    let whole = count(sign);
    let mut end = sign + whole;
    let has_point = text.get(end) == Some(&b'.');
    let fraction = if has_point { count(end + 1) } else { 0 };
    if whole + fraction == 0 {
        return None;
    }
    if has_point {
        end += 1 + fraction;
    }
    let mark = usize::from(matches!(text.get(end + 1), Some(b'+' | b'-')));
    let power = if matches!(text.get(end), Some(b'e' | b'E')) { count(end + 1 + mark) } else { 0 };
    if power > 0 {
        end += 1 + mark + power;
    }

    Some((end, has_point || power > 0))
}

pub fn float(number: f64) -> Constant {
    Constant::Float(Float(number))
}

pub fn truth(constant: &Constant) -> bool {
    match constant {
        Constant::Absent | Constant::Null => false,
        Constant::Bool(value) => *value,
        Constant::Int(number) => *number != 0,
        Constant::Float(Float(number)) => *number != 0.0,
        Constant::Text(text) => !matches!(**text, [] | [b'0']),
    }
}

pub fn number(constant: &Constant) -> Option<Constant> {
    match constant {
        Constant::Absent | Constant::Null => Some(Constant::Int(0)),
        Constant::Bool(value) => Some(Constant::Int(i64::from(*value))),
        Constant::Int(_) | Constant::Float(_) => Some(constant.clone()),
        Constant::Text(text) => numeric(text).map(|numeric| numeric.number),
    }
}

pub fn integer(constant: &Constant) -> Option<i64> {
    match number(constant).unwrap_or(Constant::Int(0)) {
        Constant::Int(number) => Some(number),
        Constant::Float(Float(number)) if number.abs() < TOO_LARGE => Some(number as i64),
        _ => None,
    }
}

pub fn plain_float(constant: &Constant) -> Option<f64> {
    match number(constant).unwrap_or(Constant::Int(0)) {
        Constant::Int(number) => Some(number as f64),
        Constant::Float(Float(number)) => Some(number),
        _ => None,
    }
}

pub fn text(constant: &Constant) -> Option<Vec<u8>> {
    match constant {
        Constant::Absent | Constant::Null | Constant::Bool(false) => Some(vec![]),
        Constant::Bool(true) => Some(b"1".to_vec()),
        Constant::Int(number) => Some(number.to_string().into_bytes()),
        Constant::Float(_) => None,
        Constant::Text(text) => Some(text.to_vec()),
    }
}
