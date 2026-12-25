use crate::phpt::Expected;
use pcre2::bytes::RegexBuilder;

const MARKS: [(char, &str); 12] = [
    ('e', "\\/"),
    ('s', "[^\\r\\n]+"),
    ('S', "[^\\r\\n]*"),
    ('a', ".+"),
    ('A', ".*"),
    ('w', "\\s*"),
    ('i', "[+-]?\\d+"),
    ('d', "\\d+"),
    ('x', "[0-9a-fA-F]+"),
    ('f', "[+-]?(?:\\d+|(?=\\.\\d))(?:\\.\\d+)?(?:[Ee][+-]?\\d+)?"),
    ('c', "."),
    ('0', "\\x00"),
];
const QUOTED: &[u8] = b".\\+*?[^]$(){}=!<>|:-#/";

pub fn agrees(expected: &Expected, printed: &[u8]) -> bool {
    match expected {
        Expected::Text(text) => text == printed,
        Expected::Marks(text) => matches(&pattern(text), printed),
        Expected::Regex(text) => matches(&escaped(text), printed),
    }
}

pub fn begins(expected: &Expected, printed: &[u8]) -> bool {
    match expected {
        Expected::Text(text) => text.starts_with(printed.trim_ascii()),
        _ => true,
    }
}

pub fn first_difference(expected: &Expected, printed: &[u8]) -> (usize, String, String) {
    let (Expected::Text(text) | Expected::Marks(text) | Expected::Regex(text)) = expected;
    let mut wanted = text.split(|byte| *byte == b'\n');
    let mut given = printed.split(|byte| *byte == b'\n');
    let mut number = 1;
    let shown = |line: Option<&[u8]>| line.map_or("no line".into(), |line| String::from_utf8_lossy(line).into_owned());
    loop {
        let (want, give) = (wanted.next(), given.next());
        let is_same = match (expected, want, give) {
            (Expected::Text(_), want, give) => want == give,
            (Expected::Marks(_), Some(want), Some(give)) => matches(&pattern(want), give),
            (Expected::Regex(_), Some(want), Some(give)) => matches(&escaped(want), give),
            _ => false,
        };
        if !is_same || want.is_none() {
            return (number, shown(want), shown(give));
        }
        number += 1;
    }
}

fn matches(pattern: &str, printed: &[u8]) -> bool {
    let regex = RegexBuilder::new().dotall(true).jit_if_available(true).build(&format!("^{pattern}$"));

    regex.is_ok_and(|regex| regex.is_match(printed).unwrap_or(false))
}

fn pattern(text: &[u8]) -> String {
    let mut quoted = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        let start = position(rest, 0).filter(|start| position(rest, start + 2).is_some());
        let Some(start) = start else {
            quoted.push_str(&quote(&rest[..position(rest, 0).unwrap_or(rest.len())]));
            break;
        };
        let end = position(rest, start + 2).unwrap_or(rest.len());
        quoted.push_str(&quote(&rest[..start]));
        quoted.push_str(&format!("({})", escaped(&rest[start + 2..end])));
        rest = &rest[end + 2..];
    }

    replaced(&quoted)
}

fn position(text: &[u8], from: usize) -> Option<usize> {
    text.get(from..)?.windows(2).position(|pair| pair == b"%r").map(|found| found + from)
}

fn quote(text: &[u8]) -> String {
    let mut quoted = String::new();
    for byte in text {
        match byte {
            0 => quoted.push_str("\\000"),
            byte if QUOTED.contains(byte) => quoted.extend(['\\', *byte as char]),
            byte => quoted.push_str(&escaped(&[*byte])),
        }
    }

    quoted
}

fn escaped(text: &[u8]) -> String {
    text.iter().map(|byte| if byte.is_ascii() { (*byte as char).to_string() } else { format!("\\x{byte:02x}") }).collect()
}

fn replaced(quoted: &str) -> String {
    let mut pattern = String::new();
    let mut rest = quoted.chars();
    while let Some(symbol) = rest.next() {
        let mark = MARKS.iter().find(|(name, _)| symbol == '%' && rest.clone().next() == Some(*name));
        match mark {
            Some((_, replacement)) => {
                rest.next();
                pattern.push_str(replacement);
            }
            None => pattern.push(symbol),
        }
    }

    pattern
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accepts(marks: &str, printed: &str) -> bool {
        agrees(&Expected::Marks(marks.into()), printed.as_bytes())
    }

    #[test]
    fn text_mark_needs_one_symbol() {
        assert!(accepts("a%sb", "axb"));
        assert!(!accepts("a%sb", "ab"));
    }

    #[test]
    fn text_mark_does_not_pass_a_line_break() {
        assert!(!accepts("a%sb", "a\nb"));
    }

    #[test]
    fn number_mark_takes_no_sign() {
        assert!(accepts("%d", "12"));
        assert!(!accepts("%d", "-12"));
    }

    #[test]
    fn float_mark_takes_an_exponent_and_an_absent_whole_part() {
        assert!(accepts("%f", ".5E-7"));
    }

    #[test]
    fn long_mark_passes_line_breaks() {
        assert!(accepts("a%Ab", "a\n\nb"));
    }

    #[test]
    fn symbols_of_a_regex_are_text() {
        assert!(accepts("array(1) { [0]=> }", "array(1) { [0]=> }"));
        assert!(!accepts("a.b", "axb"));
    }

    #[test]
    fn regex_between_two_marks_is_a_regex() {
        assert!(accepts("a%r(x|y)+%rb.", "axyxb."));
    }

    #[test]
    fn regex_mark_without_an_end_drops_the_rest_as_in_run_tests() {
        assert!(accepts("a%rb", "a"));
    }

    #[test]
    fn percent_before_a_mark_is_text() {
        assert!(accepts("%%d", "%7"));
    }

    #[test]
    fn byte_that_is_not_utf8_agrees_with_itself() {
        assert!(agrees(&Expected::Marks(b"\xff%d".to_vec()), b"\xff1"));
    }

    #[test]
    fn first_different_line_has_its_number_and_both_texts() {
        let difference = first_difference(&Expected::Marks(b"a\n%d\nc".to_vec()), b"a\n1\nd");

        assert_eq!(difference, (3, "c".into(), "d".into()));
    }

    #[test]
    fn absent_line_is_the_first_different_line() {
        let difference = first_difference(&Expected::Text(b"a\nb".to_vec()), b"a");

        assert_eq!(difference, (2, "b".into(), "no line".into()));
    }
}
