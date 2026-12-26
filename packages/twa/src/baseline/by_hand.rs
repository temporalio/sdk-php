use super::Entry;
use super::remaining::{Outdated, Remaining};
use crate::lines::Line;

pub struct ByHand<'l> {
    pub trusted: Vec<&'l Line>,
    pub valid: Vec<Entry>,
    pub incomplete: Vec<Incomplete<'l>>,
    pub outdated: Vec<Outdated>,
    pub without_an_entry: Vec<&'l Line>,
}

pub struct Incomplete<'l> {
    pub line: &'l Line,
    pub absent: Vec<&'l str>,
}

pub fn by_hand<'l>(red: &'l [Line], entries: Vec<Entry>) -> ByHand<'l> {
    let mut entries = Remaining::of(entries);
    let (trusted, others) = entries.trusted_and_others(red);
    let valid = entries.taken();
    let mut incomplete = vec![];
    let mut without_an_entry = vec![];
    for line in others {
        if let Some(entry) = entries.take(line, |_| true) {
            let absent = line.red_targets.iter();
            let absent = absent.filter(|target| !entry.red.contains(target));
            incomplete.push(Incomplete {
                line,
                absent: absent.map(String::as_str).collect(),
            });
        } else {
            without_an_entry.push(line);
        }
    }
    ByHand {
        trusted,
        valid,
        incomplete,
        outdated: entries.outdated(),
        without_an_entry,
    }
}
