use super::Unit;
use twa_ir::graph::Line;

const LAST_CODEPOINT: u32 = 0x10_ffff;

pub fn unescape_single(raw: &[u8]) -> Vec<u8> {
    let mut result = vec![];
    let mut bytes = raw.iter().peekable();
    while let Some(byte) = bytes.next() {
        match (byte, bytes.peek()) {
            (b'\\', Some(b'\\' | b'\'')) => result.extend(bytes.next()),
            _ => result.push(*byte),
        }
    }

    result
}

impl Unit<'_> {
    pub fn unescape(&self, raw: &[u8], quote: Option<u8>, line: Line) -> Vec<u8> {
        let mut position = 0;
        while let Some(byte) = raw.get(position).copied() {
            position += if byte == b'\\' { 2 } else { 1 };
            match raw.get(position - 1).filter(|_| byte == b'\\') {
                Some(b'u') => self.check_codepoint(&raw[position..], line),
                Some(b'4'..=b'7') => self.check_octal(&raw[position - 1..], line),
                _ => {}
            }
        }

        unescape(raw, quote)
    }

    fn check_codepoint(&self, raw: &[u8], line: Line) {
        let Some(inner) = raw.strip_prefix(b"{") else { return };
        let end = inner.iter().position(|byte| *byte == b'}').filter(|end| *end > 0 && inner[..*end].iter().all(u8::is_ascii_hexdigit));
        let Some(end) = end else { return self.parse_error(line, "Invalid UTF-8 codepoint escape sequence") };
        let value = u32::from_str_radix(&String::from_utf8_lossy(&inner[..end]), 16);
        if value.is_err() || value.is_ok_and(|value| value > LAST_CODEPOINT) {
            self.parse_error(line, "Invalid UTF-8 codepoint escape sequence: Codepoint too large");
        }
    }

    fn check_octal(&self, raw: &[u8], line: Line) {
        if let Some(digits) = raw.get(..3).filter(|digits| digits.iter().all(|digit| matches!(digit, b'0'..=b'7'))) {
            let message = format!("Octal escape sequence overflow \\{} is greater than \\377", String::from_utf8_lossy(digits));
            self.notice(line, "Warning", message);
        }
    }
}

fn unescape(raw: &[u8], quote: Option<u8>) -> Vec<u8> {
    let mut result = vec![];
    let mut position = 0;
    while let Some(byte) = raw.get(position).copied() {
        position += 1;
        let Some(next) = raw.get(position).copied().filter(|_| byte == b'\\') else {
            result.push(byte);
            continue;
        };
        position += 1;
        match next {
            b'n' => result.push(b'\n'),
            b't' => result.push(b'\t'),
            b'r' => result.push(b'\r'),
            b'v' => result.push(0x0b),
            b'e' => result.push(0x1b),
            b'f' => result.push(0x0c),
            b'\\' | b'$' => result.push(next),
            _ if Some(next) == quote => result.push(next),
            b'0'..=b'7' => {
                position -= 1;
                result.push(digits(raw, &mut position, 8, 3) as u8);
            }
            b'x' if raw.get(position).is_some_and(u8::is_ascii_hexdigit) => result.push(digits(raw, &mut position, 16, 2) as u8),
            b'u' if raw.get(position) == Some(&b'{') => {
                position += 1;
                let value = digits(raw, &mut position, 16, usize::MAX);
                position += 1;
                encode(value, &mut result);
            }
            _ => result.extend([b'\\', next]),
        }
    }

    result
}

fn digits(raw: &[u8], position: &mut usize, base: u32, limit: usize) -> u32 {
    let mut value: u32 = 0;
    let mut count = 0;
    while let Some(digit) = raw.get(*position).and_then(|byte| char::from(*byte).to_digit(base)).filter(|_| count < limit) {
        value = value.wrapping_mul(base).wrapping_add(digit);
        *position += 1;
        count += 1;
    }

    value
}

fn encode(value: u32, result: &mut Vec<u8>) {
    let tail = |shift: u32| 0x80 | (value >> shift & 0x3f) as u8;
    match value {
        0..0x80 => result.push(value as u8),
        0x80..0x800 => result.extend([0xc0 | (value >> 6) as u8, tail(0)]),
        0x800..0x1_0000 => result.extend([0xe0 | (value >> 12) as u8, tail(6), tail(0)]),
        _ => result.extend([0xf0 | (value >> 18) as u8, tail(12), tail(6), tail(0)]),
    }
}
