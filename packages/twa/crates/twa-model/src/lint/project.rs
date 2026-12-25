use super::not_read::joined;
use super::{Finding, NotChecked, NotRead, Report, lint};
use crate::workflow::Workflow;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Display, Formatter, Result};
use twa_ir::graph::{Line, Name};
use twa_php::index::Index;

#[derive(Default)]
pub struct ProjectReport {
    pub findings: Vec<(String, Finding)>,
    pub not_checked: Vec<NotChecked>,
    pub not_read: Vec<NotRead>,
}

pub fn lint_project(index: &Index) -> ProjectReport {
    ProjectReport::joined(index.project_classes().iter().map(|class| lint_class(index, class)))
}

pub fn lint_class(index: &Index, class: &str) -> ProjectReport {
    match Workflow::of(index, class) {
        Ok(Some(workflow)) => {
            let Report { findings, not_read } = lint(index, &workflow);

            ProjectReport { findings: findings.into_iter().map(|finding| (class.into(), finding)).collect(), not_read, not_checked: vec![] }
        }
        Ok(None) => ProjectReport { not_checked: NotChecked::without_start(index, class).into_iter().collect(), ..ProjectReport::default() },
        Err(missing) => ProjectReport { not_checked: vec![NotChecked::missing(index, class, missing)], ..ProjectReport::default() },
    }
}

fn places(all: &BTreeSet<(Name, Line)>) -> Vec<Value> {
    all.iter().map(|(file, line)| json!({"file": &**file, "line": line})).collect()
}

impl ProjectReport {
    pub fn joined(all: impl IntoIterator<Item = Self>) -> Self {
        let (mut findings, mut not_checked, mut not_read) = (BTreeMap::new(), vec![], vec![]);
        for own in all {
            for (class, finding) in own.findings {
                let known = findings.entry(finding.place()).or_insert_with(|| (class.clone(), finding.clone()));
                if known.1.unknown.is_some() && finding.unknown.is_none() {
                    *known = (class, finding);
                }
            }
            not_checked.extend(own.not_checked);
            not_read.extend(own.not_read);
        }

        Self { findings: findings.into_values().collect(), not_checked, not_read: joined(not_read) }
    }

    pub fn json(&self) -> Value {
        let findings = self.findings.iter().map(|(class, own)| {
            let chain: Vec<_> = own.chain.iter().map(|name| &**name).collect();

            json!({
                "class": class, "construct": own.construct, "reason": own.reason, "message": own.message,
                "file": &*own.file, "line": own.line, "chain": chain, "through": own.unknown.as_deref(),
            })
        });
        let not_checked = self.not_checked.iter().map(|own| json!({"class": own.class, "file": &*own.file, "line": own.line, "reason": own.reason}));
        let not_read = self.not_read.iter().map(|own| {
            let calls: Vec<_> = own.calls.iter().map(|(call, at)| json!({"call": &**call, "places": places(at)})).collect();

            json!({"cause": &*own.cause, "places": places(&own.places), "calls": calls})
        });

        json!({"findings": findings.collect::<Vec<_>>(), "not_checked": not_checked.collect::<Vec<_>>(), "not_read": not_read.collect::<Vec<_>>()})
    }
}

impl Display for ProjectReport {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        self.findings.iter().try_for_each(|(_, finding)| writeln!(formatter, "{finding}"))?;
        self.not_checked.iter().try_for_each(|class| writeln!(formatter, "{class}"))?;
        if !self.not_read.is_empty() {
            writeln!(formatter, "Not read: {}. The findings do not contain an effect of these calls.", self.not_read.len())?;
        }

        self.not_read.iter().try_for_each(|call| writeln!(formatter, "  {call}"))
    }
}
