use super::Entry;
use super::remaining::{Outdated, Remaining};
use crate::lines::Line;

pub struct Review<'l> {
    pub trusted: Vec<&'l Line>,
    pub new: Vec<&'l Line>,
    pub wrong: Vec<&'l Line>,
    pub outdated: Vec<Outdated>,
}

pub fn review<'l>(undecided: &'l [Line], red: &'l [Line], entries: Vec<Entry>) -> Review<'l> {
    let mut entries = Remaining::of(entries);
    let (trusted, new) = entries.trusted_and_others(undecided);
    for line in &new {
        entries.take(line, |_| true);
    }
    let is_named = |line: &&Line| entries.take(line, |_| true).is_some();
    Review {
        trusted,
        new,
        wrong: red.iter().filter(is_named).collect(),
        outdated: entries.outdated(),
    }
}
