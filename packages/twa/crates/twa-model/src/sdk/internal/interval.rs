use crate::sdk::effects::anything;
use crate::sdk::given::Given;
use crate::sdk::interval::{Duration, part, seconds};
use crate::sdk::method::{Form, Method};
use crate::sdk::takes::Take;
use twa_ir::effect::Effect;
use twa_ir::graph::{Constant, Float, Fold};
use twa_ir::value::{Atom, Content, Kinds};

const SECONDS_OF: &str = "seconds of an interval";
const PART_OF: &str = "part of a second of an interval";
const TOTAL_SECONDS_OF: &str = "total seconds of an interval";
const TOTAL_MILLISECONDS_OF: &str = "total milliseconds of an interval";
const TOTAL_MICROSECONDS_OF: &str = "total microseconds of an interval";

pub(in crate::sdk) const INTERVAL: &str = "Carbon\\CarbonInterval";
pub(in crate::sdk) const INTERVAL_FIELDS: &[&str] = &["wholeSeconds", "partOfSecond", "totalSeconds", "totalMilliseconds", "totalMicroseconds"];
pub(in crate::sdk) const INTERVAL_ROWS: [&str; 5] = [SECONDS_OF, PART_OF, TOTAL_SECONDS_OF, TOTAL_MILLISECONDS_OF, TOTAL_MICROSECONDS_OF];

pub const SECONDS: Method = Method {
    fold: Some(|constants| duration(constants).map(|duration| Constant::Int(duration.seconds))),
    ..Method::new(SECONDS_OF, |_| anything(), Form::Value(|given| in_seconds(given, seconds)))
};

pub const PART: Method = Method {
    fold: Some(|constants| duration(constants).map(|duration| Constant::Int(duration.milliseconds))),
    ..Method::new(PART_OF, |_| anything(), Form::Value(|given| in_seconds(given, part)))
};

pub const TOTAL_SECONDS: Method = total(TOTAL_SECONDS_OF, |constants| in_milliseconds(constants).map(|total| float(total / 1_000.0)));

pub const TOTAL_MILLISECONDS: Method = total(TOTAL_MILLISECONDS_OF, |constants| in_milliseconds(constants).map(float));

pub const TOTAL_MICROSECONDS: Method = total(TOTAL_MICROSECONDS_OF, |constants| in_milliseconds(constants).map(|total| float(total * 1_000.0)));

pub const PARSE: Method = Method::object("Temporal\\Internal\\Support\\DateInterval::parse", INTERVAL, INTERVAL_FIELDS, || {
    let parsed = INTERVAL_ROWS.map(|row| Take::Row(row, vec![Take::Parameter(0), Take::Parameter(1)]));

    INTERVAL_FIELDS.iter().zip(parsed).map(|(field, parsed)| Take::FieldOfA(INTERVAL, 0, field, Box::new(parsed))).collect()
});

pub const ASSERT: Method =
    Method::new("Temporal\\Internal\\Support\\DateInterval::assert", |operands| Effect::pure(asserted(operands)), Form::Value(|_| "TRUE".into()));

fn asserted(operands: &[Content]) -> Content {
    let is_interval = |class: &str| [NO_TIME, INTERVAL].contains(&class);
    let is_accepted = |atom: &Atom| match atom {
        Atom::Constant(constant) => matches!(constant, Constant::Int(_) | Constant::Float(_) | Constant::Text(_)),
        Atom::Object(_, class) => is_interval(class),
        _ => false,
    };
    let accepts = |content: &Content| {
        let is_scalar = (content.kinds() & !(Kinds::INT | Kinds::FLOAT | Kinds::TEXT)).is_empty();

        is_scalar && content.array().is_none() && content.atoms().iter().all(is_accepted) && content.classes().iter().all(|class| is_interval(class))
    };

    if operands.first().is_some_and(accepts) { Content::constant(Constant::Bool(true)) } else { Content::bool() }
}

fn in_seconds(given: &Given, field: fn(&Given, usize) -> String) -> String {
    if ["Null", "\"second\"", "\"seconds\""].contains(&given.operand(1)) { field(given, 0) } else { "Opaque".into() }
}

pub(in crate::sdk) const TIME_LIMIT: &str = "milliseconds of a time limit";
const NO_TIME: &str = "DateInterval";

pub const TIME_LIMIT_ROW: Method =
    Method::new(TIME_LIMIT, |operands| Effect::pure(time_limit(operands)), Form::Value(|given| format!("Milliseconds({}, {})", given.state, given.operand(0))));

fn time_limit(operands: &[Content]) -> Content {
    let [interval, milliseconds] = operands else { return Content::any() };
    let has_no_time = |atom: &Atom| matches!(atom, Atom::Constant(Constant::Null)) || matches!(atom, Atom::Object(_, class) if **class == *NO_TIME);
    let is_unknown = interval.is_open() || milliseconds.is_open();
    let times = milliseconds.constants().filter_map(|constant| if let Constant::Float(Float(time)) = constant { Some(*time as i64) } else { None });
    let none = interval.atoms().iter().any(has_no_time).then_some(0);
    let known = Content::atoms_of(times.chain(none).map(|time| Atom::Constant(Constant::Int(time))));

    if is_unknown || known.is_nothing() { Content::any_of(Kinds::INT) } else { known }
}

const fn total(name: &'static str, fold: Fold) -> Method {
    Method { fold: Some(fold), ..Method::new(name, |_| Effect::pure(Content::any_of(Kinds::FLOAT)), Form::Value(|_| "Opaque".into())) }
}

fn in_milliseconds(constants: &[Constant]) -> Option<f64> {
    duration(constants).map(|duration| duration.seconds as f64 * 1_000.0 + duration.milliseconds as f64)
}

fn float(number: f64) -> Constant {
    Constant::Float(Float(number))
}

fn duration(constants: &[Constant]) -> Option<Duration> {
    let (value, format) = constants.split_first()?;

    Duration::of(value, format.first())
}
