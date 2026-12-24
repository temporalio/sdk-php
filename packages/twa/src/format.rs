#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    Value { position: usize, conversion: char, width: usize, fill: char, is_left: bool },
    Unknown,
}

pub fn pieces(format: &str) -> Option<Vec<Piece>> {
    let mut result = vec![];
    let mut next = 0;
    let mut rest = format;
    while let Some((text, specification)) = rest.split_once('%') {
        result.push(Piece::Text(text.into()));
        if let Some(after) = specification.strip_prefix('%') {
            result.push(Piece::Text("%".into()));
            rest = after;
            continue;
        }
        let end = specification.char_indices().find(|(index, char)| char.is_ascii_alphabetic() && !specification[..*index].ends_with('\''))?.0;
        result.push(piece(&specification[..end], specification[end..].chars().next()?, &mut next)?);
        rest = &specification[end + 1..];
    }
    result.push(Piece::Text(rest.into()));

    Some(result)
}

fn piece(modifiers: &str, conversion: char, next: &mut usize) -> Option<Piece> {
    let (position, mut modifiers) = match modifiers.split_once('$') {
        Some((position, modifiers)) => (position.parse::<usize>().ok()?.checked_sub(1)?, modifiers),
        None => {
            *next += 1;
            (*next - 1, modifiers)
        }
    };
    let (mut fill, mut is_left) = (' ', false);
    while let Some(first) = modifiers.chars().next() {
        match first {
            '0' | ' ' => fill = first,
            '-' => is_left = true,
            '\'' => fill = modifiers[1..].chars().next()?,
            _ => break,
        }
        let length = if first == '\'' { 1 + fill.len_utf8() } else { 1 };
        modifiers = &modifiers[length..];
    }
    let is_exact = modifiers.chars().all(|char| char.is_ascii_digit()) && matches!(conversion, 's' | 'd') && fill.is_ascii() && !(is_left && fill == '0');
    let width = if modifiers.is_empty() { Some(0) } else { modifiers.parse().ok() };

    Some(match width {
        Some(width) if is_exact => Piece::Value { position, conversion, width, fill, is_left },
        _ if "bcdeEfFgGhHosuxX".contains(conversion) => Piece::Unknown,
        _ => return None,
    })
}
