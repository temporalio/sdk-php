use super::Entry;
use crate::lines::Line;

pub struct Outdated {
    pub entry: Entry,
    pub left: u32,
}

#[derive(Default)]
pub struct Review<'l> {
    pub trusted: Vec<&'l Line>,
    pub new: Vec<&'l Line>,
    pub wrong: Vec<&'l Line>,
    pub outdated: Vec<Outdated>,
}

pub fn review<'l>(undecided: &'l [Line], red: &'l [Line], entries: Vec<Entry>) -> Review<'l> {
    let mut entries = Remaining::of(entries);
    let mut review = Review::default();
    let mut others = vec![];
    for line in undecided {
        match entries.take(line, |entry| entry.possible == line.entry.possible) {
            true => review.trusted.push(line),
            false => others.push(line),
        }
    }
    for line in others {
        match entries.take(line, |entry| line.has_only_red_targets_of(entry)) {
            true => review.trusted.push(line),
            false => review.new.push(line),
        }
    }
    for line in &review.new {
        entries.take(line, |_| true);
    }
    for line in red {
        if entries.take(line, |_| true) {
            review.wrong.push(line);
        }
    }
    review.outdated = entries.0;
    review.outdated.retain(|outdated| outdated.left > 0);
    review
}

struct Remaining(Vec<Outdated>);

impl Remaining {
    fn of(entries: Vec<Entry>) -> Self {
        let entries = entries.into_iter();
        let remaining = entries.map(|entry| Outdated {
            left: entry.count,
            entry,
        });
        Self(remaining.collect())
    }

    fn take(&mut self, line: &Line, is_accepted: impl Fn(&Entry) -> bool) -> bool {
        let mut remaining = self.0.iter_mut();
        let found = remaining.find(|remaining| {
            remaining.left > 0
                && remaining.entry.has_the_place_of(&line.entry)
                && is_accepted(&remaining.entry)
        });
        found.is_some_and(|remaining| {
            remaining.left -= 1;
            true
        })
    }
}
