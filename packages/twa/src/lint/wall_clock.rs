use super::arguments::{Arguments, argument, missing};
use super::body::Found;
use super::file::Scan;
use super::rule::Rule;
use crate::lint::arguments::gives_a_date;
use crate::lint::arguments::takes_the_current_time;
use crate::php::WALL_CLOCK;
use mago_syntax::cst;

pub(super) const RULE: Rule = Rule { reason: WALL_CLOCK, function: Some(function), static_method: Some(static_method), instance: Some(instance), ..Rule::NONE };

fn function(scan: &Scan, found: &Found, name: &str, list: Option<Arguments>) -> bool {
    match name {
        "date" | "gmdate" | "idate" | "strftime" | "gmstrftime" => scan.missing_timestamp(list, 1),
        "getdate" | "localtime" => scan.missing_timestamp(list, 0),
        "strtotime" => missing(scan, list, 1, b"baseTimestamp") && takes_the_current_time(scan, found, list, b"datetime"),
        "date_create" | "date_create_immutable" | "intlcal_from_date_time" => takes_the_current_time(scan, found, list, b"datetime"),
        "mktime" | "gmmktime" => list.map_or(0, |list| list.len()) < 6,
        "date_create_from_format" | "date_create_immutable_from_format" => list.is_none_or(|list| scan.uses_clock(list)),
        _ => false,
    }
}

fn static_method(scan: &Scan, found: &Found, class: &str, method: &str, list: Option<Arguments>) -> bool {
    let carbon = CARBON.contains(&class);
    match method {
        "getnow" | "createinstance" if matches!(class, "intlcalendar" | "intlgregoriancalendar") => true,
        "fromdatetime" if matches!(class, "intlcalendar" | "intlgregoriancalendar") => takes_the_current_time(scan, found, list, b"datetime"),
        "createfromformat" | "rawcreatefromformat" if carbon || matches!(class, "datetime" | "datetimeimmutable") => {
            list.is_none_or(|list| scan.uses_clock(list))
        }
        "now" | "today" | "tomorrow" | "yesterday" | "createfromtime" | "createfromtimestring" | "createfromdate" if carbon => true,
        "parse" | "rawparse" | "parsefromlocale" | "make" | "construct" if carbon => takes_the_current_time(scan, found, list, b"time"),
        "create" | "createsafe" | "createstrict" | "createmidnightdate" if carbon => {
            let fields = [b"year".as_slice(), b"month", b"day", b"hour", b"minute", b"second"];
            let count = if method == "createmidnightdate" { 3 } else { 6 };
            fields[..count].iter().enumerate().any(|(i, name)| missing(scan, list, i, name)) && !gives_a_date(scan, found, list, b"year")
        }
        _ => false,
    }
}

fn instance(scan: &Scan, found: &Found, class: &str, list: Option<Arguments>) -> bool {
    match class {
        "datetime" | "datetimeimmutable" => takes_the_current_time(scan, found, list, b"datetime"),
        "intlgregoriancalendar" => missing(scan, list, 2, b"dayOfMonth"),
        _ => CARBON.contains(&class) && takes_the_current_time(scan, found, list, b"time"),
    }
}

pub(super) const CARBON: &[&str] =
    &["carbon\\carbon", "carbon\\carbonimmutable", "illuminate\\support\\carbon", "illuminate\\support\\facades\\date", "cake\\chronos\\chronos"];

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
