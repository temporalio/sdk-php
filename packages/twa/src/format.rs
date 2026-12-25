pub fn count_of_values(format: &str) -> Option<usize> {
    let mut next = 0;
    let mut count = 0;
    let mut rest = format;
    while let Some((_, specification)) = rest.split_once('%') {
        if let Some(after) = specification.strip_prefix('%') {
            rest = after;
            continue;
        }
        let end = specification.char_indices().find(|(index, char)| char.is_ascii_alphabetic() && !specification[..*index].ends_with('\''))?.0;
        count = count.max(position(&specification[..end], &mut next)?);
        if !"bcdeEfFgGhHosuxX".contains(specification[end..].chars().next()?) {
            return None;
        }
        rest = &specification[end + 1..];
    }

    Some(count)
}

fn position(modifiers: &str, next: &mut usize) -> Option<usize> {
    if modifiers.contains('*') {
        return None;
    }
    match modifiers.split_once('$') {
        Some((position, _)) => position.parse().ok().filter(|position| *position > 0),
        None => {
            *next += 1;
            Some(*next)
        }
    }
}
