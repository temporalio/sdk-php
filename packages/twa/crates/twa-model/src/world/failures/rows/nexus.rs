use super::Class::{Certain, Impossible, Possible};
use super::Shape::{Application, Plain, Timeout};
use super::{Row, SCHEDULE_TO_START, each, has_no_window, never_ends_the_attempt, start_and_attempt_fit};

const CODE: &str = "a Nexus handler that gives it";
const NO_HISTORY: &str = "a server that gives it, and no history shows this";

pub const ROWS: &[Row] = &[
    Row(Plain("HandlerException"), each, Certain),
    Row(Application(false), each, Possible(CODE)),
    Row(Application(true), each, Possible(CODE)),
    Row(Timeout(1), |limits| !never_ends_the_attempt(limits), Certain),
    Row(Timeout(2), |limits| limits.get(SCHEDULE_TO_START).is_some(), Possible(NO_HISTORY)),
    Row(Timeout(3), has_no_window, Impossible),
    Row(Timeout(3), start_and_attempt_fit, Possible(NO_HISTORY)),
    Row(Timeout(3), each, Certain),
    Row(Plain("TerminatedFailure"), each, Possible(CODE)),
    Row(Plain("CanceledFailure"), each, Possible(CODE)),
    Row(Plain("ServerFailure"), each, Possible(NO_HISTORY)),
];
