use super::arguments::{Arguments, argument, missing};
use super::body::{Found, Receiver};
use super::file::Scan;
use super::rule::Rule;
use mago_syntax::cst;

const WALL_CLOCK: &str = "wall clock";

pub(super) const RULE: Rule = Rule {
    reason: WALL_CLOCK,
    functions: &["time", "microtime", "hrtime", "gettimeofday", "intlcal_get_now", "intlcal_create_instance"],
    function: Some(function),
    static_method: Some(static_method),
    instance: Some(instance),
    ..Rule::NONE
};

fn function(scan: &Scan, found: &Found, name: &str, list: Option<Arguments>) -> bool {
    match name {
        "date" | "gmdate" | "idate" | "strftime" | "gmstrftime" => scan.missing_timestamp(list, 1),
        "getdate" | "localtime" => scan.missing_timestamp(list, 0),
        "strtotime" => missing(scan, list, 1, b"baseTimestamp") && !fixed_date(scan, found, list, b"datetime"),
        "date_create" | "date_create_immutable" | "intlcal_from_date_time" => !fixed_date(scan, found, list, b"datetime"),
        "mktime" | "gmmktime" => list.map_or(0, Arguments::len) < 6,
        "date_create_from_format" | "date_create_immutable_from_format" => list.is_none_or(|list| scan.uses_clock(list)),
        _ => false,
    }
}

fn static_method(scan: &Scan, found: &Found, class: &str, method: &str, list: Option<Arguments>) -> bool {
    let carbon = CARBON.contains(&class);
    match method {
        "getnow" | "createinstance" if matches!(class, "intlcalendar" | "intlgregoriancalendar") => true,
        "fromdatetime" if matches!(class, "intlcalendar" | "intlgregoriancalendar") => !fixed_date(scan, found, list, b"datetime"),
        "createfromformat" | "rawcreatefromformat" if carbon || matches!(class, "datetime" | "datetimeimmutable") => {
            list.is_none_or(|list| scan.uses_clock(list))
        }
        "now" | "today" | "tomorrow" | "yesterday" | "createfromtime" | "createfromtimestring" | "createfromdate" if carbon => true,
        "parse" | "rawparse" | "parsefromlocale" | "make" | "construct" if carbon => !fixed_date(scan, found, list, b"time"),
        "create" | "createsafe" | "createstrict" | "createmidnightdate" if carbon => {
            let fields = [b"year".as_slice(), b"month", b"day", b"hour", b"minute", b"second"];
            let count = if method == "createmidnightdate" { 3 } else { 6 };
            fields[..count].iter().enumerate().any(|(i, name)| missing(scan, list, i, name)) && !fixed_date(scan, found, list, b"year")
        }
        _ => false,
    }
}

fn instance(scan: &Scan, found: &Found, class: &str, list: Option<Arguments>) -> bool {
    match class {
        "datetime" | "datetimeimmutable" => !fixed_date(scan, found, list, b"datetime"),
        "intlgregoriancalendar" => missing(scan, list, 2, b"dayOfMonth"),
        _ => CARBON.contains(&class) && !fixed_date(scan, found, list, b"time"),
    }
}

pub(super) const CARBON: &[&str] =
    &["carbon\\carbon", "carbon\\carbonimmutable", "illuminate\\support\\carbon", "illuminate\\support\\facades\\date", "cake\\chronos\\chronos"];

pub(super) fn fixed_date(scan: &Scan, found: &Found, list: Option<Arguments>, parameter: &[u8]) -> bool {
    let Some(value) = argument(list, 0, parameter).and_then(|arg| scan.string(arg)) else { return false };
    let value = value.trim();
    if let Some(seconds) = value.strip_prefix('@') {
        return seconds.parse::<i64>().is_ok()
            || seconds
                .split_once('.')
                .is_some_and(|(whole, part)| whole.parse::<i64>().is_ok() && !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    }
    let shape = value.to_ascii_uppercase().replace(|c: char| c.is_ascii_digit(), "0");
    let Some(time) = shape.strip_prefix("0000-00-00").and_then(|s| s.strip_prefix(['T', ' '])).and_then(|s| s.strip_prefix("00:00")) else { return false };
    let zone = match time.strip_prefix(":00") {
        Some(rest) => rest.strip_prefix(".0").map_or(rest, |s| s.trim_start_matches('0')),
        None => time,
    };
    match zone.trim() {
        "Z" | "UTC" | "GMT" | "+00:00" | "-00:00" | "+0000" | "-0000" => true,
        "" => {
            matches!(argument(list,1,b"timezone").and_then(|arg| scan.receiver(arg,found)), Some(Receiver::Class(class)) if class.eq_ignore_ascii_case("DateTimeZone"))
        }
        _ => false,
    }
}
impl<'a> Scan<'a> {
    pub(super) fn missing_timestamp(&self, list: Option<Arguments>, index: usize) -> bool {
        if let Some(value) = argument(list, index, b"timestamp") {
            return matches!(value, cst::Expression::Literal(cst::Literal::Null(_))) || self.constant(value).is_some_and(|value| value.is_null());
        }
        if let Some(Arguments::List(args)) = list {
            for (i, arg) in args.iter().enumerate() {
                if let cst::Argument::Positional(arg) = arg
                    && arg.ellipsis.is_some()
                    && i <= index
                    && let Some(array) = self.constant(arg.value.unparenthesized())
                {
                    return array.get(index - i).or_else(|| array.get("timestamp")).is_none_or(|value| value.is_null());
                }
            }
        }
        true
    }

    pub(super) fn uses_clock(&self, list: Arguments) -> bool {
        let Some(format) = argument(Some(list), 0, b"format").and_then(|value| self.string(value)) else { return false };
        let mut fields = String::new();
        let mut chars = format.chars();
        while let Some(ch) = chars.next() {
            match ch {
                '\\' => {
                    chars.next();
                }
                '!' | '|' | 'U' => return false,
                _ => fields.push(ch),
            }
        }
        !fields.contains(['Y', 'y', 'X', 'x'])
            || !fields.contains(['m', 'n', 'F', 'M'])
            || !fields.contains(['d', 'j'])
            || !fields.contains(['H', 'G', 'h', 'g'])
            || !fields.contains('i')
            || !fields.contains('s')
    }
}
