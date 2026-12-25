use crate::mark::Mark;
use crate::not_checked::NotChecked;
use crate::report::{Finding, NotRead, joined};
use std::collections::{BTreeMap, BTreeSet};
use twa_php::position::Position;

pub struct ProjectReport {
    pub classes: Vec<ClassReport>,
    pub not_checked: Vec<NotChecked>,
}

pub struct ClassReport {
    pub class: String,
    pub findings: Vec<Placed>,
    pub not_read: Vec<NotRead>,
}

pub struct Placed {
    pub finding: Finding,
    pub position: Position,
}

impl ClassReport {
    pub fn mark(&self) -> Mark {
        match (self.findings.is_empty(), self.not_read.is_empty()) {
            (false, _) if self.findings.iter().any(|placed| placed.finding.unknown.is_none()) => Mark::Red,
            (false, _) => Mark::Yellow,
            (true, false) => Mark::Grey,
            (true, true) => Mark::Green,
        }
    }
}

impl ProjectReport {
    pub fn findings(&self) -> Vec<(BTreeSet<&str>, &Placed)> {
        let mut findings = BTreeMap::new();
        for own in &self.classes {
            for placed in &own.findings {
                let (classes, known) = findings.entry(placed.finding.place()).or_insert((BTreeSet::new(), placed));
                classes.insert(&*own.class);
                if known.finding.unknown.is_some() && placed.finding.unknown.is_none() {
                    *known = placed;
                }
            }
        }
        let mut findings: Vec<_> = findings.into_values().collect();
        findings.sort_by_key(|(_, placed)| (&placed.finding.file, placed.position.start));

        findings
    }

    pub fn not_read(&self) -> Vec<NotRead> {
        joined(self.classes.iter().flat_map(|own| own.not_read.iter().cloned()))
    }
}
