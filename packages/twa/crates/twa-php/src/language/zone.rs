use super::classes;
use twa_ir::graph::{Constant, Row};
use twa_ir::value::{Atom, Content, Kinds};

const DATE: &str = "DateTimeInterface";
const MUTABLE_DATES: [&str; 2] = ["DateTime", "Carbon\\Carbon"];
const OF_A_MOMENT: &str = "createFromTimestamp";
const FORMATS: [&str; 2] = ["date_format", "format"];
const CHANGES: [&str; 2] = ["date_modify", "modify"];
const CLOCK_READERS: [&str; 2] = ["todatestring", "todatetimestring"];
const CLOCK_WRITERS: [&str; 8] = ["date_date_set", "date_isodate_set", "date_time_set", "endofday", "setdate", "setisodate", "settime", "startofday"];
const MOMENT_READERS: [&str; 2] = ["date_timestamp_get", "gettimestamp"];
const ZONE_READERS: [&str; 8] =
    ["date_offset_get", "date_timezone_get", "getoffset", "gettimezone", "json_encode", "toatomstring", "toiso8601string", "torfc3339string"];
const ZONE_WRITERS: [&str; 2] = ["date_timezone_set", "settimezone"];
const CLOCK_LETTERS: &[u8] = b"dDjlNSwzWFmMntLoYyaAgGhHi";
const MOMENT_LETTERS: &[u8] = b"BU";
const ZONE_LETTERS: &[u8] = b"IOPTZcepr";
const LETTERS_THAT_READ_A_ZONE: &[u8] = b"OPTUep";
const NAMED_ZONES: [&[u8]; 2] = [b"Z", b"UTC"];
const SIGNS: [u8; 2] = *b"+-";
const HALVES_OF_A_DAY: [&[u8]; 2] = [b"am", b"pm"];
const LENGTH_OF_A_DAY: usize = "0000-00-00".len();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateUse {
    Clock,
    Moment,
    Zone,
    SetsClock,
    SetsZone,
    Open,
}

impl DateUse {
    pub fn of(row: &Row, operands: &[Content]) -> Option<Self> {
        let name = row.name.to_ascii_lowercase();
        let method = name.rsplit("::").next()?;
        let text = operands.get(1).map(|operand| if let Some(Atom::Constant(Constant::Text(text))) = operand.single() { Some(&**text) } else { None });

        match method {
            method if FORMATS.contains(&method) => text.flatten().map_or(Some(Self::Open), shown),
            method if CHANGES.contains(&method) => text.flatten().is_some_and(|text| !is_distance(text)).then_some(Self::SetsClock),
            method if CLOCK_READERS.contains(&method) => Some(Self::Clock),
            method if CLOCK_WRITERS.contains(&method) => Some(Self::SetsClock),
            method if MOMENT_READERS.contains(&method) => Some(Self::Moment),
            method if ZONE_READERS.contains(&method) => Some(Self::Zone),
            method if ZONE_WRITERS.contains(&method) => Some(Self::SetsZone),
            _ => None,
        }
    }
}

pub fn can_be_a_date(content: &Content) -> bool {
    content.kinds().has(Kinds::OBJECT) || classes_of(content).any(|class| classes::is_a(class, DATE))
}

pub fn gives_a_moment(row: &Row) -> bool {
    row.name.rsplit("::").next().is_some_and(|method| method.eq_ignore_ascii_case(OF_A_MOMENT))
}

pub fn is_a_mutable_date(content: &Content) -> bool {
    classes_of(content).any(|class| MUTABLE_DATES.iter().any(|date| classes::is_a(class, date)))
}

pub fn is_shown(format: &Constant) -> bool {
    !matches!(format, Constant::Text(format) if matches!(shown(format), None | Some(DateUse::Moment)))
}

pub fn is_format_with_zone(format: &Constant) -> bool {
    matches!(format, Constant::Text(format) if has_letter(format, LETTERS_THAT_READ_A_ZONE))
}

pub fn starts_with_a_moment(text: &[u8]) -> bool {
    text.starts_with(b"@")
}

pub fn is_known_moment(date: &Constant) -> bool {
    matches!(date, Constant::Text(text) if starts_with_a_moment(text) || has_zone(text) || is_distance(text))
}

fn classes_of(content: &Content) -> impl Iterator<Item = &str> {
    let own = content.atoms().iter().filter_map(|atom| if let Atom::Object(_, class) = atom { Some(&**class) } else { None });

    content.classes().iter().map(|class| &**class).chain(own)
}

fn shown(format: &[u8]) -> Option<DateUse> {
    match [CLOCK_LETTERS, MOMENT_LETTERS, ZONE_LETTERS].map(|letters| has_letter(format, letters)) {
        [false, false, false] => None,
        [true, false, false] => Some(DateUse::Clock),
        [false, true, false] => Some(DateUse::Moment),
        _ => Some(DateUse::Zone),
    }
}

fn has_letter(format: &[u8], letters: &[u8]) -> bool {
    let is_escaped = |position: usize| position.checked_sub(1).is_some_and(|before| format[before] == b'\\');

    format.iter().enumerate().any(|(position, letter)| letters.contains(letter) && !is_escaped(position))
}

fn has_zone(text: &[u8]) -> bool {
    let time = text.get(LENGTH_OF_A_DAY..).unwrap_or_default();
    let is_offset = |sign: usize| time.len() > sign + 1 && time[sign + 1..].iter().all(|symbol| symbol.is_ascii_digit() || *symbol == b':');

    NAMED_ZONES.iter().any(|zone| time.ends_with(zone)) || time.contains(&b'/') || time.iter().rposition(|symbol| SIGNS.contains(symbol)).is_some_and(is_offset)
}

fn is_distance(text: &[u8]) -> bool {
    let is_number = |symbol: &u8| symbol.is_ascii_digit() || SIGNS.contains(symbol);
    let is_part = |symbol: &u8| symbol.is_ascii_alphabetic() || *symbol == b' ' || is_number(symbol);
    let is_time = HALVES_OF_A_DAY.iter().any(|half| text.ends_with(half));

    !is_time && text.first().is_some_and(is_number) && text.iter().all(is_part) && text.iter().any(u8::is_ascii_alphabetic)
}
