use super::super::zone::starts_with_a_moment;
use twa_ir::graph::Constant;

const RESETS: [char; 3] = ['!', '|', 'U'];
const WHOLE: [&str; 4] = ["YyXx", "mnFM", "dj", "GHghisuv"];
const DATE: &str = "0000-00-00";
const ZONES: [&str; 4] = ["Z", "UTC", "+00:00", ""];

pub fn is_fixed(constant: &Constant) -> bool {
    let Constant::Text(text) = constant else { return false };
    let Ok(text) = std::str::from_utf8(text) else { return false };
    if let Some(stamp) = text.strip_prefix('@') {
        return !stamp.is_empty() && stamp.bytes().all(|byte| byte.is_ascii_digit());
    }
    let Some((date, rest)) = text.split_at_checked(DATE.len()) else { return false };
    let time = rest.trim_start_matches([' ', 'T']);
    let clock = time.find(|symbol: char| !matches!(symbol, '0'..='9' | ':' | '.')).unwrap_or(time.len());

    has_form(date, DATE) && is_day(date) && (rest.is_empty() || (is_clock(&time[..clock]) && ZONES.contains(&time[clock..].trim())))
}

pub fn is_relative(constant: &Constant) -> bool {
    !is_fixed(constant) && !matches!(constant, Constant::Text(text) if starts_with_a_moment(text))
}

fn is_day(date: &str) -> bool {
    ("01".."13").contains(&&date[5..7]) && ("01".."32").contains(&&date[8..])
}

fn is_clock(clock: &str) -> bool {
    let has_known_form = [5, 8].into_iter().any(|length| clock.len() == length && has_form(clock, &"00:00:00"[..length]));

    has_known_form && &clock[..2] < "24" && clock[3..].split(':').all(|part| part < "60")
}

fn has_form(text: &str, form: &str) -> bool {
    text.len() == form.len() && text.bytes().zip(form.bytes()).all(|(own, form)| if form == b'0' { own.is_ascii_digit() } else { own == form })
}

const WORDS: [&str; 6] = ["", "now", "today", "tomorrow", "yesterday", "midnight"];
const UNITS: [&str; 11] = ["sec", "second", "min", "minute", "hour", "day", "week", "fortnight", "month", "year", "weekday"];

fn text(constant: &Constant) -> Option<&str> {
    match constant {
        Constant::Text(text) => std::str::from_utf8(text).ok(),
        _ => None,
    }
}

pub fn is_known_date(constant: &Constant) -> bool {
    matches!(constant, Constant::Absent) || is_fixed(constant) || text(constant).is_some_and(|text| WORDS.contains(&text) || is_modifier(text))
}

pub fn is_known_modifier(constant: &Constant) -> bool {
    text(constant).is_some_and(is_modifier)
}

fn is_modifier(text: &str) -> bool {
    let rest = text.strip_prefix(['+', '-']).unwrap_or(text);
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let unit = rest[digits..].trim_start_matches(' ');

    (1..=9).contains(&digits) && UNITS.contains(&unit.strip_suffix('s').unwrap_or(unit))
}

pub fn is_known_interval(constant: &Constant) -> bool {
    let Some(rest) = text(constant).and_then(|text| text.strip_prefix('P')) else { return false };
    let (days, time) = rest.split_once('T').map_or((rest, None), |(days, time)| (days, Some(time)));

    !rest.is_empty() && has_parts(days, "YMD") && time.is_none_or(|time| !time.is_empty() && has_parts(time, "HMS"))
}

fn has_parts(text: &str, units: &str) -> bool {
    let mut units = units.chars();
    let mut rest = text;
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let Some(unit) = rest[digits..].chars().next() else { return false };
        if !(1..=9).contains(&digits) || !units.any(|own| own == unit) {
            return false;
        }
        rest = &rest[digits + 1..];
    }

    true
}

pub fn is_known_zone(constant: &Constant) -> bool {
    matches!(constant, Constant::Absent | Constant::Null) || text(constant).is_some_and(|text| ["UTC", "GMT", "Z"].contains(&text) || is_offset(text))
}

fn is_offset(text: &str) -> bool {
    text.strip_prefix(['+', '-']).is_some_and(|offset| has_form(offset, "00:00") && offset < "13:00" && &offset[3..] < "60")
}

pub fn is_whole_format(constant: &Constant) -> bool {
    let Some(text) = text(constant) else { return false };
    let fields = fields(text);

    RESETS.iter().any(|letter| fields.contains(letter)) || WHOLE.iter().all(|field| field.chars().any(|letter| fields.contains(&letter)))
}

fn fields(text: &str) -> Vec<char> {
    let mut fields = vec![];
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        if letter == '\\' {
            letters.next();
        } else {
            fields.push(letter);
        }
    }

    fields
}
