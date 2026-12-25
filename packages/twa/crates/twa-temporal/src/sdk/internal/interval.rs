use crate::sdk::effects::anything;
use crate::sdk::interval::Duration;
use crate::sdk::method::Method;
use crate::sdk::takes::Take;
use twa_ir::effect::Effect;
use twa_ir::graph::{Constant, Float, Fold};
use twa_ir::value::{Atom, Content, Kinds};

const NO_TIME: &str = "DateInterval";
const SECONDS_OF: &str = "seconds of an interval";
const PART_OF: &str = "part of a second of an interval";
const TOTAL_SECONDS_OF: &str = "total seconds of an interval";
const TOTAL_MILLISECONDS_OF: &str = "total milliseconds of an interval";
const TOTAL_MICROSECONDS_OF: &str = "total microseconds of an interval";

pub(in crate::sdk) const INTERVAL: &str = "Carbon\\CarbonInterval";
pub(in crate::sdk) const INTERVAL_FIELDS: &[&str] = &["wholeSeconds", "partOfSecond", "totalSeconds", "totalMilliseconds", "totalMicroseconds"];
pub(in crate::sdk) const INTERVAL_ROWS: [&str; 5] = [SECONDS_OF, PART_OF, TOTAL_SECONDS_OF, TOTAL_MILLISECONDS_OF, TOTAL_MICROSECONDS_OF];

pub const SECONDS: Method =
    Method { fold: Some(|constants| duration(constants).map(|duration| Constant::Int(duration.seconds))), ..Method::value(SECONDS_OF, |_| anything()) };

pub const PART: Method =
    Method { fold: Some(|constants| duration(constants).map(|duration| Constant::Int(duration.milliseconds))), ..Method::value(PART_OF, |_| anything()) };

pub const TOTAL_SECONDS: Method = total(TOTAL_SECONDS_OF, |constants| in_milliseconds(constants).map(|total| float(total / 1_000.0)));

pub const TOTAL_MILLISECONDS: Method = total(TOTAL_MILLISECONDS_OF, |constants| in_milliseconds(constants).map(float));

pub const TOTAL_MICROSECONDS: Method = total(TOTAL_MICROSECONDS_OF, |constants| in_milliseconds(constants).map(|total| float(total * 1_000.0)));

pub const PARSE: Method = Method::object("Temporal\\Internal\\Support\\DateInterval::parse", INTERVAL, INTERVAL_FIELDS, || {
    let parsed = INTERVAL_ROWS.map(|row| Take::Row(row, vec![Take::Parameter(0), Take::Parameter(1)]));

    INTERVAL_FIELDS.iter().zip(parsed).map(|(field, parsed)| Take::FieldOfA(INTERVAL, 0, field, Box::new(parsed))).collect()
});

pub const ASSERT: Method = Method::value("Temporal\\Internal\\Support\\DateInterval::assert", |operands| Effect::pure(asserted(operands)));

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

const fn total(name: &'static str, fold: Fold) -> Method {
    Method { fold: Some(fold), ..Method::value(name, |_| Effect::pure(Content::any_of(Kinds::FLOAT))) }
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
