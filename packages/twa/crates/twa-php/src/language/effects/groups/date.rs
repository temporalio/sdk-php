use super::super::class::{
    Class::{NotKnown, Reads},
    ENVIRONMENT, PURE, SHARED_STATE, TIME_ZONE,
};
use super::super::group::{Group, Rows};
use twa_ir::effect::Read::{Setting, TimeZone};

pub const GROUP: Group = Group {
    extensions: &["date", "time"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (TIME_ZONE, &["date_sun_info"]),
            (Reads(&[TimeZone, Setting]), &["date_sunrise", "date_sunset"]),
            (ENVIRONMENT, &["datetimezone::listidentifiers", "timezone_identifiers_list", "timezone_version_get"]),
            (SHARED_STATE, &["date_get_last_errors", "datetime::getlasterrors", "datetimeimmutable::getlasterrors"]),
            (
                NotKnown("the text of the date decides if the clock is read"),
                &[
                    "datetime::__set_state",
                    "datetime::__unserialize",
                    "datetime::__wakeup",
                    "datetimeimmutable::__set_state",
                    "datetimeimmutable::__unserialize",
                    "datetimeimmutable::__wakeup",
                    "datetimeinterface::__unserialize",
                    "datetimeinterface::__wakeup",
                ],
            ),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
