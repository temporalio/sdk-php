use super::effects::anything;
use super::internal::{INTERVAL, INTERVAL_FIELDS, INTERVAL_ROWS};
use super::method::{Form, Method};
use super::takes::Take;
use twa_ir::graph::Constant;

const COUNT: &str = "count of a unit of time";

macro_rules! unit {
    ($name:literal, $unit:literal) => {
        Method::object(concat!("Carbon\\CarbonInterval::", $name), INTERVAL, INTERVAL_FIELDS, || {
            let count = Take::Row(COUNT, vec![Take::Parameter(0)]);

            INTERVAL_ROWS.map(|row| Take::Row(row, vec![count.clone(), Take::Constant(Constant::text($unit))])).into()
        })
    };
}

const COUNT_ROW: Method = Method {
    fold: Some(|constants| if constants == [Constant::Null] { Some(Constant::Int(1)) } else { constants.first().cloned() }),
    ..Method::new(COUNT, |_| anything(), Form::Value(|given| format!("(IF {0} = Null THEN 1 ELSE {0})", given.operand(0))))
};

pub(super) const METHODS: &[Method] = &[
    COUNT_ROW,
    unit!("millisecond", "millisecond"),
    unit!("milliseconds", "millisecond"),
    unit!("second", "second"),
    unit!("seconds", "second"),
    unit!("minute", "minute"),
    unit!("minutes", "minute"),
    unit!("hour", "hour"),
    unit!("hours", "hour"),
    unit!("day", "day"),
    unit!("days", "day"),
    unit!("week", "week"),
    unit!("weeks", "week"),
    unit!("month", "month"),
    unit!("months", "month"),
    unit!("year", "year"),
    unit!("years", "year"),
];
