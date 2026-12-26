use super::groups::{add_described, add_new, counted};
use super::indented;
use super::line::Shown;
use super::steps::rows;
use super::told::ToldSteps;
use crate::baseline::Entry;
use crate::check::{Check, Root};
use crate::graph::{Colour, Place, path};
use std::collections::BTreeMap;

pub struct Methods<'c, 'p> {
    check: &'c Check<'p>,
    pub steps: ToldSteps,
    described: BTreeMap<(&'static str, &'c Place, &'c Entry), &'c str>,
}

impl<'c, 'p> Methods<'c, 'p> {
    pub fn new(check: &'c Check<'p>) -> Self {
        Self {
            check,
            steps: ToldSteps::default(),
            described: BTreeMap::new(),
        }
    }

    pub fn block(&mut self, root: &Root<'c>) -> String {
        let check = self.check;
        let method = check.project.graph.function(root.function).name.as_str();
        self.steps.start_a_method();
        let undecided = root.new.iter().map(|line| Shown::undecided(check, line));
        let undecided = undecided.collect();
        if root.colour != Colour::Red {
            let undecided = self.lines(method, "undecided", undecided);
            return format!("{method} is undecided\n{undecided}");
        }
        let red = if root.red.is_empty() {
            self.path_of_a_package(root)
        } else {
            let red = root.red.iter().map(|red| Shown::red(check, method, red));
            self.lines(method, "red", red.collect())
        };
        let title = if root.new.is_empty() {
            ""
        } else {
            "    and has undecided lines\n"
        };
        let undecided = self.lines(method, "undecided", undecided);
        format!("{method} is red\n{red}{title}{undecided}")
    }

    fn path_of_a_package(&mut self, root: &Root) -> String {
        let proven = &self.check.look.spread.proven;
        let steps = path(&self.check.project.graph, proven, root.row);
        indented("    ", &self.steps.steps(&rows(self.check, &steps)))
    }

    fn lines(&mut self, method: &'c str, colour: &'static str, lines: Vec<Shown<'c>>) -> String {
        let mut new = vec![];
        let mut described = vec![];
        for (shown, count) in counted(lines) {
            let key = (colour, &shown.line.place, &shown.line.entry);
            if let Some(first) = self.described.get(&key) {
                add_described(&mut described, shown, first);
            } else {
                self.described.insert(key, method);
                add_new(&mut new, shown, count);
            }
        }
        let mut text = String::new();
        for group in new {
            text += &indented("    ", &group.sources);
            text += &group.first.description(group.count);
            text += &indented("        ", &self.steps.path(&group.first.path));
        }
        for group in described {
            text += &group.title(colour);
            text += &indented("        ", &group.sources);
            text += &indented("        ", &self.steps.way(&group.way));
        }
        text
    }
}
