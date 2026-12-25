use super::super::functions::When::{Above, Always, Below, NoNumber, OddFloat};
use super::super::functions::row;
use super::Library;

const OWNER: &str = "carbon\\carboninterval::";
const LARGE: i64 = 1 << 40;
const GROUPS: [&str; 2] = ["week", "weeks"];
const UNITS: [&str; 9] = ["microsecond", "millisecond", "second", "minute", "hour", "day", "week", "month", "year"];

pub const LIBRARY: Library = Library {
    classes: &["Carbon\\CarbonInterval	dateinterval,jsonserializable"],
    signatures: &["carbon\\carboninterval::total	-	float	unit:string:", "carbon\\carboninterval::spec	-	string"],
    facts: &[
        row("carbon\\carboninterval::unit").raises(&[(NoNumber(0), "Throwable"), (OddFloat(0), "Exception")]),
        row("carbon\\carboninterval::group").raises(&[
            (NoNumber(0), "Throwable"),
            (OddFloat(0), "Exception"),
            (Below(0, -LARGE), "Exception"),
            (Above(0, LARGE), "Exception"),
        ]),
        row("carbon\\carboninterval::total").raises(&[(Always, "InvalidArgumentException")]),
        row("carbon\\carboninterval::spec"),
    ],
};

fn names() -> impl Iterator<Item = String> {
    UNITS.into_iter().flat_map(|unit| [unit.to_string(), format!("{unit}s")])
}

pub fn signatures() -> impl Iterator<Item = &'static str> {
    names().map(|name| format!("{OWNER}{name}\t-s\tstatic\tvalue:mixed:?").leak() as &str)
}

pub fn family(name: &str) -> String {
    match name.strip_prefix(OWNER) {
        Some(method) if GROUPS.contains(&method) => format!("{OWNER}group"),
        Some(method) if names().any(|unit| unit == method) => format!("{OWNER}unit"),
        _ => name.into(),
    }
}
