use super::given::Given;
use twa_ir::graph::Constant;

const LARGEST: i64 = 2_147_483_647;
const UNITS: [(&str, i64); 8] = [
    ("millisecond", 1),
    ("second", 1_000),
    ("minute", 60_000),
    ("hour", 3_600_000),
    ("day", 86_400_000),
    ("week", 604_800_000),
    ("month", 2_419_200_000),
    ("year", 29_030_400_000),
];

pub(super) struct Duration {
    pub seconds: i64,
    pub milliseconds: i64,
}

impl Duration {
    pub fn of(value: &Constant, format: Option<&Constant>) -> Option<Self> {
        let unit = match format {
            Some(Constant::Text(unit)) => unit_size(std::str::from_utf8(unit).ok()?)?,
            _ => 1_000,
        };
        match value {
            Constant::Null => Self::new(0),
            Constant::Int(count) => Self::new(normal(*count, unit)?),
            Constant::Text(text) => Self::new(sum(std::str::from_utf8(text).ok()?)?),
            _ => None,
        }
    }

    fn new(total: i64) -> Option<Self> {
        let duration = Self { seconds: total / 1_000, milliseconds: total % 1_000 };

        (duration.seconds.abs() <= LARGEST).then_some(duration)
    }
}

pub(super) fn seconds(given: &Given, position: usize) -> String {
    known(given, position).map_or_else(|| format!("WholeSeconds({}, {})", given.state, given.operand(position)), |duration| duration.seconds.to_string())
}

pub(super) fn part(given: &Given, position: usize) -> String {
    known(given, position).map_or_else(|| format!("PartOfSecond({}, {})", given.state, given.operand(position)), |duration| duration.milliseconds.to_string())
}

fn known(given: &Given, position: usize) -> Option<Duration> {
    let operand = given.operand(position);
    let text = operand.strip_prefix('"').and_then(|text| text.strip_suffix('"')).filter(|text| !text.contains(['"', '\\']));
    let value = text.map(Constant::text).or_else(|| operand.parse().ok().map(Constant::Int))?;

    Duration::of(&value, None)
}

fn normal(count: i64, unit: i64) -> Option<i64> {
    let total = count.checked_mul(unit)?;
    if total >= 0 {
        return Some(total);
    }
    let (seconds, milliseconds) = (total.div_euclid(1_000), total.rem_euclid(1_000));
    let (minutes, hours, days) = (seconds.div_euclid(60), seconds.div_euclid(3_600), seconds.div_euclid(86_400));
    let days = if days % 7 == 0 { days } else { days % 7 };

    Some((days * 86_400 + hours % 24 * 3_600 + minutes % 60 * 60 + seconds % 60) * 1_000 + milliseconds)
}

fn sum(text: &str) -> Option<i64> {
    let words: Vec<_> = text.split_whitespace().collect();
    let mut parts = words.chunks(2).map(|pair| match pair {
        [count, unit] => count.parse::<i64>().ok()?.checked_mul(unit_size(unit)?),
        _ => None,
    });

    parts.try_fold(0_i64, |total, part| total.checked_add(part?)).filter(|_| !words.is_empty())
}

fn unit_size(name: &str) -> Option<i64> {
    let name = name.trim_end_matches('s');

    UNITS.iter().find(|unit| unit.0 == name).map(|unit| unit.1)
}
