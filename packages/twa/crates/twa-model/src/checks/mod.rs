mod awaits_are_yielded;
mod can_finish;
mod certain;
mod cleanup_runs_after_cancel;
mod compensations_all_start;
mod conditions;
mod finishes;
mod finishes_after_cancel;
mod finishes_after_each_message;
mod handlers_finish;
mod never_stops;
mod no_open_operation;
mod no_php_error;
mod starts;
mod watch;

use crate::reduction::Fact;
use std::collections::{BTreeMap, BTreeSet};

pub use certain::{CLAIM, COUNT, DATA, EXCEPTION, FAILURE, TEXT};
pub use cleanup_runs_after_cancel::NAME as CLEANUP_RUNS_AFTER_CANCEL;
pub(crate) use compensations_all_start::WATCH;
pub use conditions::{BEFORE_THE_LAST_MESSAGE, COMMAND, ERROR, MADE_UP, condition, conditions};
pub use finishes_after_each_message::check as finishes_after_each_message;
pub use never_stops::check as never_stops;
pub use watch::{Ghost, Watch};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ends,
    Never,
    Reaches,
}

#[derive(Clone, Debug)]
pub struct Check {
    pub name: String,
    pub formula: String,
    pub kind: Kind,
    pub reads: Option<Fact>,
    pub watches: Option<Ghost>,
    pub definition: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub operations: Vec<String>,
    pub results: BTreeMap<String, BTreeSet<String>>,
    pub cleanups: BTreeMap<String, String>,
    pub unknown_cleanups: BTreeSet<String>,
    pub claims: BTreeSet<String>,
    pub has_awaits: bool,
    pub has_versions: bool,
    pub has_compensations: bool,
    pub handles_cancellation: bool,
}

pub fn standard(facts: &Facts) -> Vec<Check> {
    let each = [can_finish::check(), finishes::check(), no_open_operation::check(), no_php_error::check(), handlers_finish::check()];
    let awaits = facts.has_awaits.then(awaits_are_yielded::check);
    let compensations = facts.has_compensations.then(compensations_all_start::check);

    each.into_iter().chain(awaits).chain(compensations).chain(starts::checks(&facts.operations)).collect()
}

pub fn after_cancel(facts: &Facts) -> Vec<Check> {
    if !facts.handles_cancellation {
        return vec![];
    }
    let cleanup = (!facts.cleanups.is_empty() || !facts.unknown_cleanups.is_empty()).then(|| cleanup_runs_after_cancel::check(facts.cleanups.keys()));

    [finishes_after_cancel::check()].into_iter().chain(cleanup).collect()
}
