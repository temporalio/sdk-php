use crate::value::Value;

const ECHO_DIGITS: usize = 14;
const EXACT_DIGITS: i32 = 17;
const SPACES: &[u8] = b" \t\n\r\x0b\x0c";

pub fn echo_text(number: f64) -> String {
    general(number, Some(ECHO_DIGITS), 'E')
}

pub fn exact_text(number: f64) -> String {
    general(number, None, 'E')
}

pub fn general(number: f64, digits: Option<usize>, exponent_mark: char) -> String {
    if number.is_nan() {
        return "NAN".into();
    }
    let sign = if number.is_sign_negative() { "-" } else { "" };
    if number.is_infinite() {
        return format!("{sign}INF");
    }

    format!("{sign}{}", positive(number.abs(), digits, exponent_mark))
}

fn positive(number: f64, digits: Option<usize>, exponent_mark: char) -> String {
    let limit = digits.map_or(EXACT_DIGITS, |digits| digits as i32);
    let scientific = digits.map_or_else(|| shortest(number), |digits| format!("{number:.*e}", digits - 1));
    let (mantissa, exponent) = scientific.split_once('e').unwrap();
    let mantissa = mantissa.replace('.', "");
    let digits = Some(mantissa.trim_end_matches('0')).filter(|digits| !digits.is_empty()).unwrap_or("0");
    let point = exponent.parse::<i32>().unwrap() + 1;

    if point > limit || point < -3 {
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() { "0" } else { rest };
        return format!("{first}.{rest}{exponent_mark}{:+}", point - 1);
    }
    if point <= 0 {
        return format!("0.{}{digits}", "0".repeat(point.unsigned_abs() as usize));
    }
    let point = point as usize;
    if digits.len() <= point {
        return format!("{digits:0<point$}");
    }

    format!("{}.{}", &digits[..point], &digits[point..])
}

fn shortest(number: f64) -> String {
    let shortest = format!("{number:e}");
    let digits = shortest.bytes().take_while(|byte| *byte != b'e').filter(u8::is_ascii_digit).count();
    let nearest = format!("{number:.*e}", digits - 1);

    if nearest.parse() == Ok(number) { nearest } else { shortest }
}

pub fn numeric(text: &[u8]) -> Option<(Value, bool)> {
    let start = text.iter().take_while(|byte| SPACES.contains(byte)).count();
    let text = &text[start..];
    let (length, is_float) = length(text)?;
    let digits = std::str::from_utf8(&text[..length]).unwrap();
    let is_followed = !text[length..].iter().all(|byte| SPACES.contains(byte));
    let integer = (!is_float).then(|| digits.parse().ok()).flatten();

    Some((integer.map_or_else(|| Value::Float(digits.parse().unwrap()), Value::Int), is_followed))
}

fn length(text: &[u8]) -> Option<(usize, bool)> {
    let count = |from: usize| text[from.min(text.len())..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    let sign = usize::from(matches!(text.first(), Some(b'+' | b'-')));
    let whole = count(sign);
    let mut end = sign + whole;
    let fraction = if text.get(end) == Some(&b'.') { count(end + 1) } else { 0 };
    if whole + fraction == 0 {
        return None;
    }
    let has_point = text.get(end) == Some(&b'.');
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn echo_has_fourteen_digits() {
        assert_eq!(echo_text(1.0 / 3.0), "0.33333333333333");
    }

    #[test]
    fn exact_text_is_the_shortest_that_gives_the_number() {
        assert_eq!(exact_text(0.1 + 0.2), "0.30000000000000004");
    }

    #[test]
    fn echo_of_a_large_number_has_an_exponent() {
        assert_eq!(echo_text(1e15), "1.0E+15");
    }

    #[test]
    fn exact_text_of_a_large_number_has_an_exponent_after_seventeen_digits() {
        assert_eq!(exact_text(1e17), "1.0E+17");
    }

    #[test]
    fn exact_text_of_a_tie_has_the_even_digit() {
        assert_eq!(exact_text(4_667_719_148_552_025.0 / 4.0), "1166929787138006.2");
    }

    #[test]
    fn number_with_space_around_is_whole() {
        assert_eq!(format!("{:?}", numeric(b" 12\n")), "Some((Int(12), false))");
    }

    #[test]
    fn number_before_text_is_followed() {
        assert_eq!(format!("{:?}", numeric(b"1.5e3x")), "Some((Float(1500.0), true))");
    }

    #[test]
    fn text_without_a_number_is_none() {
        assert_eq!(format!("{:?}", numeric(b".e3")), "None");
    }

    #[test]
    fn integer_that_is_too_large_is_a_float() {
        assert_eq!(format!("{:?}", numeric(b"9223372036854775808")), "Some((Float(9.223372036854776e18), false))");
    }
}
