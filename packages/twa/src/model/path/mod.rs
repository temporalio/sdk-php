mod events;
mod finding;
mod way;

use super::question::Question;
use super::run::Moment;
use super::table::Table;
use super::tree::Place;
use events::Events;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathStep {
    pub place: Place,
    pub event: String,
}

pub fn path(table: &Table, question: Question, moments: &[Moment]) -> Vec<PathStep> {
    let mut events = Events::new(table);
    if let Some(first) = moments.first() {
        events.begin(&first.state);
    }
    for pair in moments.windows(2) {
        events.add(&pair[0].state, &pair[1]);
    }
    if let Some(last) = moments.last() {
        events.add_finding(question, &last.state);
    }
    events.steps
}
