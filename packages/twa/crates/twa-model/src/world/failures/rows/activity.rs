use super::Class::{Certain, Impossible, Possible};
use super::Shape::{Application, Plain, Timeout};
use super::{
    LATE_ATTEMPT, Row, SCHEDULE_TO_CLOSE, SCHEDULE_TO_START, START_TO_CLOSE, each, ends_before_the_window, has_no_attempt_limit, has_no_window,
    never_ends_the_attempt, start_and_attempt_fit,
};
use crate::sdk::Attempts;
use crate::world::failures::concrete::{Concrete, Listed};
use crate::world::implementation::Final;

const HEARTBEAT: &str = "heartbeatTimeout";
pub const FINAL_CODE: &str = "an implementation that throws it with nonRetryable";
const RUN_TIMEOUT: &str = "a run timeout of the client";
const EACH_ATTEMPT_IN_THE_WINDOW: &str = "attempts that all end in the ScheduleToClose timeout";
const FINAL_EXCEPTION: &str = "an exception of nonRetryableExceptions";
const LARGE_DATA: &str = "a failure or a result above the size limit of the server";

pub const ROWS: &[Row] = &[
    Row(Application(true), throws_a_final_failure, Certain),
    Row(Application(true), throws_no_final_failure, Impossible),
    Row(Application(true), each, Possible(FINAL_CODE)),
    Row(Application(false), |limits| !has_no_attempt_limit(limits), Certain),
    Row(Application(false), |limits| !has_no_window(limits), Certain),
    Row(Application(false), throws_a_final_exception, Certain),
    Row(Application(false), |limits| limits.listed == Listed::Other, Possible(FINAL_EXCEPTION)),
    Row(Application(false), each, Possible(RUN_TIMEOUT)),
    Row(Timeout(1), never_ends_the_attempt, Impossible),
    Row(Timeout(1), has_no_attempt_limit, Impossible),
    Row(Timeout(1), is_the_last_attempt, Certain),
    Row(Timeout(1), each, Possible(EACH_ATTEMPT_IN_THE_WINDOW)),
    Row(Timeout(2), has_a_queue_limit, Certain),
    Row(Timeout(3), |limits| has_one_attempt(limits) && has_no_window(limits), Impossible),
    Row(Timeout(3), has_no_window, Possible(RUN_TIMEOUT)),
    Row(Timeout(3), outlasts_the_window, Certain),
    Row(Timeout(3), |limits| has_one_attempt(limits) && start_and_attempt_fit(limits), Impossible),
    Row(Timeout(3), each, Possible(LATE_ATTEMPT)),
    Row(Timeout(4), never_misses_a_heartbeat, Impossible),
    Row(Timeout(4), has_no_attempt_limit, Impossible),
    Row(Timeout(4), is_the_last_attempt, Certain),
    Row(Timeout(4), each, Possible(EACH_ATTEMPT_IN_THE_WINDOW)),
    Row(Plain("ServerFailure"), each, Possible(LARGE_DATA)),
];

pub fn throws_a_final_failure(limits: &Concrete) -> bool {
    limits.thrown.is_final == Final::Thrown
}

pub fn throws_no_final_failure(limits: &Concrete) -> bool {
    limits.thrown.is_final == Final::Never
}

fn throws_a_final_exception(limits: &Concrete) -> bool {
    limits.listed == Listed::Thrown
}

fn has_one_attempt(limits: &Concrete) -> bool {
    limits.attempts == Attempts::Exactly(1)
}

fn is_the_last_attempt(limits: &Concrete) -> bool {
    has_one_attempt(limits) || has_no_window(limits)
}

fn has_a_queue_limit(limits: &Concrete) -> bool {
    limits.get(SCHEDULE_TO_START).or(limits.get(SCHEDULE_TO_CLOSE)).is_some()
}

fn outlasts_the_window(limits: &Concrete) -> bool {
    limits.get(SCHEDULE_TO_START).is_none() || has_no_attempt_limit(limits) || never_ends_the_attempt(limits)
}

fn never_misses_a_heartbeat(limits: &Concrete) -> bool {
    !ends_before_the_window(limits, HEARTBEAT) || limits.get(START_TO_CLOSE).is_some_and(|attempt| limits.get(HEARTBEAT) >= Some(attempt))
}
