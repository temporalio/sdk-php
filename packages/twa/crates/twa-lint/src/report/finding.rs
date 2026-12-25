use super::claims::Claimed;
use super::written::written;
use crate::facts::{Facts, Owner};
use crate::rule::{Definition, Found, FoundAt};
use twa_ir::graph::{Line, Name};
use twa_ir::questions::Caller;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub code: &'static str,
    pub reason: &'static str,
    pub message: &'static str,
    pub construct: String,
    pub file: String,
    pub line: Line,
    pub chain: Vec<String>,
    pub unknown: Option<String>,
}

pub(super) struct Places<'a> {
    pub facts: &'a Facts<'a>,
    pub claimed: Claimed<'a>,
}

struct Reached {
    construct: String,
    file: Name,
    line: Line,
    chain: Vec<Name>,
    unknown: Option<Name>,
}

impl Finding {
    pub(crate) fn place(&self) -> (String, Line, String) {
        (self.file.clone(), self.line, self.construct.clone())
    }

    pub(super) fn rank(&self) -> (bool, usize) {
        (self.unknown.is_some(), self.chain.len())
    }
}

impl Places<'_> {
    pub fn finding(&self, definition: &Definition, found: Found) -> Option<Finding> {
        let Found { place, construct, message, unknown, then } = found;
        let Reached { construct, file, line, chain, unknown } = match place {
            FoundAt::Declaration { file, line, name } => Reached { construct, file, line, chain: vec![name], unknown },
            FoundAt::Code(context, line) => {
                let mut way = self.facts.ways.to(context)?;
                way.push(Caller { context, line, unknown: None });

                self.reached(way, construct, unknown, definition.covers_packages)?
            }
            FoundAt::Way(way) => self.reached(way, construct, unknown, definition.covers_packages)?,
        };
        let chain = chain.into_iter().chain(then.into_iter().filter_map(|context| self.facts.title(context)));
        let Definition { code, reason, message: own, .. } = *definition;

        Some(Finding {
            code,
            reason,
            message: message.unwrap_or(own),
            construct,
            file: file.to_string(),
            line,
            chain: chain.map(|title| title.to_string()).collect(),
            unknown: unknown.map(|unknown| unknown.to_string()),
        })
    }

    fn reached(&self, mut way: Vec<Caller>, construct: String, unknown: Option<Name>, covers_packages: bool) -> Option<Reached> {
        let own = way.last()?;
        let construct = written(self.facts.bind, self.facts.bound.routine(own.context).key.function, own.line, construct);
        while matches!(self.facts.owner(way.last()?.context), Owner::Made) {
            way.pop();
        }
        let construct = match self.facts.owner(way.last()?.context) {
            Owner::Project(_) => construct,
            Owner::Package if covers_packages => format!("{construct} in {}()", self.facts.bound.routine(way.last()?.context).routine.name),
            Owner::Package | Owner::Sdk | Owner::Made => return None,
        };
        let (last, file) = way.iter().rev().find_map(|caller| match self.facts.owner(caller.context) {
            Owner::Project(path) => Some((caller, path)),
            _ => None,
        })?;
        let chain = way.iter().filter(|caller| matches!(self.facts.owner(caller.context), Owner::Project(_) | Owner::Package));
        let chain = chain.filter_map(|caller| self.facts.title(caller.context)).collect();
        let unknown = way.iter().find_map(|caller| caller.unknown.clone()).or(unknown).or_else(|| self.claimed.of_finding(&way, &construct));

        Some(Reached { construct, file, line: last.line, chain, unknown })
    }
}
