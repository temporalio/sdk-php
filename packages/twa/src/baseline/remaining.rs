use super::Entry;
use crate::lines::Line;

pub struct Outdated {
    pub entry: Entry,
    pub left: u32,
}

pub struct Remaining(Vec<Outdated>);

impl Remaining {
    pub fn of(entries: Vec<Entry>) -> Self {
        let entries = entries.into_iter();
        let remaining = entries.map(|entry| Outdated {
            left: entry.count,
            entry,
        });
        Self(remaining.collect())
    }

    pub fn trusted_and_others<'l>(&mut self, lines: &'l [Line]) -> (Vec<&'l Line>, Vec<&'l Line>) {
        let is_equal = |line: &&Line| {
            let entry = self.take(line, |entry| entry.names() == line.entry.names());
            entry.is_some()
        };
        let (mut trusted, others): (Vec<_>, Vec<_>) = lines.iter().partition(is_equal);
        let has_the_red_targets = |line: &&Line| {
            let entry = self.take(line, |entry| line.has_only_red_targets_of(entry));
            entry.is_some()
        };
        let (with_less, others): (Vec<_>, Vec<_>) =
            others.into_iter().partition(has_the_red_targets);
        trusted.extend(with_less);
        (trusted, others)
    }

    pub fn take(&mut self, line: &Line, is_accepted: impl Fn(&Entry) -> bool) -> Option<&Entry> {
        let mut remaining = self.0.iter_mut();
        let found = remaining.find(|remaining| {
            remaining.left > 0
                && remaining.entry.has_the_place_of(&line.entry)
                && is_accepted(&remaining.entry)
        })?;
        found.left -= 1;
        Some(&found.entry)
    }

    pub fn taken(&self) -> Vec<Entry> {
        let taken = self.0.iter().map(|remaining| Entry {
            count: remaining.entry.count - remaining.left,
            ..remaining.entry.clone()
        });
        taken.filter(|entry| entry.count > 0).collect()
    }

    pub fn outdated(self) -> Vec<Outdated> {
        let mut outdated = self.0;
        outdated.retain(|outdated| outdated.left > 0);
        outdated
    }
}
