use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Entry {
    pub file: String,
    pub function: String,
    pub line: String,
    pub calls: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub possible: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub red: Vec<String>,
    pub count: u32,
}

impl Entry {
    pub fn is_by_hand(&self) -> bool {
        !self.red.is_empty()
    }

    pub fn names(&self) -> &[String] {
        if self.is_by_hand() {
            &self.red
        } else {
            &self.possible
        }
    }

    pub fn has_the_place_of(&self, other: &Self) -> bool {
        self.has_the_line_of(other) && self.calls == other.calls
    }

    pub fn has_the_line_of(&self, other: &Self) -> bool {
        self.file == other.file && self.function == other.function && self.line == other.line
    }
}

pub fn counted(entries: impl IntoIterator<Item = Entry>) -> Vec<Entry> {
    let mut counts = BTreeMap::new();
    for entry in entries {
        *counts.entry(Entry { count: 0, ..entry }).or_default() += entry.count;
    }
    let counts = counts.into_iter();
    counts
        .map(|(entry, count)| Entry { count, ..entry })
        .collect()
}
