use super::steps::{kind_in_brackets, kind_of, rows};
use super::targets;
use super::told::Path;
use crate::check::{Check, RedLine};
use crate::graph::{Called, Step, path_along, path_through};
use crate::lines::Line;
use crate::names::without_positions;
use std::collections::BTreeMap;

pub struct Shown<'c> {
    pub line: &'c Line,
    pub path: Path,
    function: Option<&'c str>,
    targets: Vec<String>,
}

impl<'c> Shown<'c> {
    pub fn red(check: &Check, method: &str, red: &RedLine<'c>) -> Self {
        let line = red.line;
        let steps = path_along(&check.project.graph, &check.look.spread.proven, &red.way);
        let start = steps.iter().position(|step| line.rows.contains(&step.call));
        let (way, steps) = steps.split_at(start.unwrap_or(0));
        let targets = red_targets(check, line);
        Self {
            line,
            path: Path {
                way: rows(check, way),
                line: rows(check, steps),
                starts_with_the_head: steps.len() == 1 || is_in_the_head(steps, &targets),
            },
            function: Some(line.entry.function.as_str()).filter(|name| *name != method),
            targets,
        }
    }

    pub fn undecided(check: &Check, line: &'c Line) -> Self {
        let possible = &check.look.spread.possible;
        let steps = path_through(&check.project.graph, possible, &line.causes);
        let targets = line.entry.possible.clone();
        Self {
            line,
            path: Path {
                way: vec![],
                line: rows(check, &steps),
                starts_with_the_head: is_in_the_head(&steps, &targets),
            },
            function: None,
            targets,
        }
    }

    pub fn source(&self) -> String {
        let place = &self.line.place;
        format!("{}:{} {}", place.file, place.line, self.line.entry.line)
    }

    pub fn has_the_description_of(&self, other: &Self) -> bool {
        self.function == other.function
            && self.line.entry.calls == other.line.entry.calls
            && self.targets == other.targets
            && self.path.differs_only_in_the_line_of(&other.path)
    }

    pub fn description(&self, count: usize) -> String {
        let function = self
            .function
            .map(|name| format!("        in function {name}\n"));
        let count = (count > 1).then(|| format!("        count {count}\n"));
        format!(
            "{}        calls {}\n{}{}",
            function.unwrap_or_default(),
            self.line.entry.calls,
            targets(&self.targets),
            count.unwrap_or_default()
        )
    }
}

fn is_in_the_head(steps: &[Step], targets: &[String]) -> bool {
    steps.first().is_some_and(|step| match step.called {
        Called::Function { choices, .. } => choices < 2 && targets.len() == 1,
        Called::NotKnown(_) => true,
    })
}

fn red_targets(check: &Check, line: &Line) -> Vec<String> {
    let functions = line.causes.iter().filter_map(|cause| cause.red_function());
    let targets = functions.map(|function| {
        let name = &check.project.graph.function(function).name;
        let kind = kind_in_brackets(kind_of(check, function));
        (without_positions(name), kind)
    });
    let targets: BTreeMap<_, _> = targets.collect();
    let targets = targets.into_iter();
    targets.map(|(name, kind)| name + &kind).collect()
}
