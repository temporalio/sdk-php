use super::{kind_in_brackets, kind_of, shown, steps_of, undecided_lines};
use crate::check::{Check, RedLine, Root};
use crate::graph::{path, path_along};
use crate::lines::Line;
use crate::names::without_positions;
use std::collections::BTreeMap;

pub fn red_root(check: &Check, root: &Root) -> String {
    let graph = &check.project.graph;
    let name = &graph.function(root.function).name;
    let mut lines: String = if root.red.is_empty() {
        let steps = path(graph, &check.look.spread.proven, root.row);
        steps_of(check, "    ", &steps)
    } else {
        let lines = counted(&root.red).into_iter();
        lines
            .map(|(red, count)| red_line(check, name, red, count))
            .collect()
    };
    if !root.new.is_empty() {
        lines += "    and has undecided lines\n";
        lines += &undecided_lines(check, root);
    }
    format!("{name} is red\n{lines}")
}

fn counted<'r, 'l>(lines: &'r [RedLine<'l>]) -> Vec<(&'r RedLine<'l>, u32)> {
    let mut counted: Vec<(&RedLine, u32)> = vec![];
    for red in lines {
        let mut before = counted.iter_mut();
        match before.find(|(other, _)| other.line.is_equal(red.line)) {
            Some((_, count)) => *count += 1,
            None => counted.push((red, 1)),
        }
    }
    counted
}

fn red_line(check: &Check, method: &str, red: &RedLine, count: u32) -> String {
    let RedLine { line, way } = red;
    let steps = path_along(&check.project.graph, &check.look.spread.proven, way);
    let steps = match steps.as_slice() {
        [_] => &[],
        steps => steps,
    };
    let function = &line.entry.function;
    let function = if function == method {
        String::new()
    } else {
        format!("        in function {function}\n")
    };
    let count = if count > 1 {
        format!("        count {count}\n")
    } else {
        String::new()
    };
    let steps = steps_of(check, "        ", steps);
    shown(line, &function, &targets_of(check, line), &(count + &steps))
}

fn targets_of(check: &Check, line: &Line) -> Vec<String> {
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
