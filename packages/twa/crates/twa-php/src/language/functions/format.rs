use twa_ir::graph::Constant;
use twa_ir::value::Content;

const FILLER: u8 = b'\'';
const LOCAL_KINDS: &[u8] = b"eEfgG'";
const KINDS: &[u8] = b"bcdeEfFgGosuxX";

fn formats(content: &Content) -> Option<Vec<usize>> {
    if content.is_open() || content.array().is_some() || content.atoms().len() != content.constants().count() {
        return None;
    }

    content.constants().map(values).collect()
}

pub fn needs_other(content: &Content) -> bool {
    formats(content).is_none()
}

pub fn needs_more(content: &Content, given: usize) -> bool {
    formats(content).is_none_or(|counts| counts.iter().any(|count| *count > given))
}

pub fn has_local_number(text: &[u8]) -> bool {
    let is_end = |byte: &&u8| byte.is_ascii_alphabetic() || **byte == FILLER;

    text.split(|byte| *byte == b'%').skip(1).any(|part| part.iter().find(is_end).is_some_and(|kind| LOCAL_KINDS.contains(kind)))
}

fn values(format: &Constant) -> Option<usize> {
    let Constant::Text(text) = format else { return None };
    let (mut next, mut most) = (0, 0);
    let mut rest = &text[..];
    while let Some(start) = rest.iter().position(|byte| *byte == b'%') {
        rest = &rest[start + 1..];
        if rest.first() == Some(&b'%') {
            rest = &rest[1..];
            continue;
        }
        let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
        let number = if rest.get(digits) == Some(&b'$') { Some(std::str::from_utf8(&rest[..digits]).ok()?.parse::<usize>().ok()?) } else { None };
        rest = if number.is_some() { &rest[digits + 1..] } else { rest };
        let length = specifier(rest)?;
        rest = &rest[length..];
        match number {
            Some(0) => return None,
            Some(number) => most = most.max(number),
            None => next += 1,
        }
    }

    Some(most.max(next))
}

fn specifier(text: &[u8]) -> Option<usize> {
    let mut position = 0;
    while let Some(byte) = text.get(position) {
        match byte {
            b'\'' => position += 2,
            b'-' | b'+' | b' ' | b'0' => position += 1,
            _ => break,
        }
    }
    let width = digits(text, position);
    position += width;
    let mut precision = 0;
    if text.get(position) == Some(&b'.') {
        precision = digits(text, position + 1);
        position += 1 + precision;
    }
    let is_kind = text.get(position).is_some_and(|byte| KINDS.contains(byte));

    (is_kind && width < 4 && precision < 3).then_some(position + 1)
}

fn digits(text: &[u8], position: usize) -> usize {
    text[position.min(text.len())..].iter().take_while(|byte| byte.is_ascii_digit()).count()
}
