use super::Class::{Certain, Impossible, Possible};
use super::Shape::{Application, Plain, Timeout};
use super::{FINAL_CODE, LATE_ATTEMPT, Row, each, has_no_window, never_ends_the_attempt, throws_a_final_failure, throws_no_final_failure};

pub const ROWS: &[Row] = &[
    Row(Application(true), throws_a_final_failure, Certain),
    Row(Application(true), throws_no_final_failure, Impossible),
    Row(Application(true), each, Possible(FINAL_CODE)),
    Row(Application(false), each, Certain),
    Row(Timeout(1), |limits| !never_ends_the_attempt(limits), Certain),
    Row(Timeout(3), has_no_window, Impossible),
    Row(Timeout(3), never_ends_the_attempt, Certain),
    Row(Timeout(3), each, Possible(LATE_ATTEMPT)),
    Row(Plain("CanceledFailure"), each, Possible("a local activity that throws it")),
];
