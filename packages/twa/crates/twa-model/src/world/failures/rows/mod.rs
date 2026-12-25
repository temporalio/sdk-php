mod activity;
mod child;
mod external;
mod local;
mod nexus;

pub use activity::{FINAL_CODE, throws_a_final_failure, throws_no_final_failure};

use super::concrete::Concrete;
use crate::sdk::{Attempts, Kind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Application(bool),
    Timeout(i64),
    Plain(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Class {
    Certain,
    Possible(&'static str),
    Impossible,
}

pub struct Row(pub Shape, pub fn(&Concrete) -> bool, pub Class);

const START_TO_CLOSE: &str = "startToCloseTimeout";
const SCHEDULE_TO_START: &str = "scheduleToStartTimeout";
const SCHEDULE_TO_CLOSE: &str = "scheduleToCloseTimeout";
const LATE_ATTEMPT: &str = "an attempt that starts late in the ScheduleToClose timeout";

pub fn rows(kind: Kind) -> &'static [Row] {
    match kind {
        Kind::Activity => activity::ROWS,
        Kind::LocalActivity => local::ROWS,
        Kind::ChildWorkflow => child::ROWS,
        Kind::Nexus => nexus::ROWS,
        Kind::External => external::ROWS,
    }
}

pub fn class(shape: Shape, limits: &Concrete) -> Class {
    let row = rows(limits.kind).iter().find(|Row(own, applies, _)| *own == shape && applies(limits));

    row.map_or(Class::Impossible, |Row(.., class)| *class)
}

fn each(_: &Concrete) -> bool {
    true
}

fn has_no_window(limits: &Concrete) -> bool {
    limits.get(SCHEDULE_TO_CLOSE).is_none()
}

fn ends_before_the_window(limits: &Concrete, timeout: &str) -> bool {
    limits.get(timeout).is_some_and(|duration| limits.get(SCHEDULE_TO_CLOSE).is_none_or(|window| duration < window))
}

fn never_ends_the_attempt(limits: &Concrete) -> bool {
    !ends_before_the_window(limits, START_TO_CLOSE)
}

fn start_and_attempt_fit(limits: &Concrete) -> bool {
    match (limits.get(SCHEDULE_TO_START), limits.get(START_TO_CLOSE), limits.get(SCHEDULE_TO_CLOSE)) {
        (Some(start), Some(attempt), Some(window)) => start + attempt < window,
        _ => false,
    }
}

fn has_no_attempt_limit(limits: &Concrete) -> bool {
    !matches!(limits.attempts, Attempts::Exactly(_))
}
