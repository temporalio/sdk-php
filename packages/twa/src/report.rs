use crate::check::{Check, Root};
use crate::graph::{Colour, Graph, Step, path};
use crate::lines::Line;

pub fn report(check: &Check) -> String {
    let red = check.roots.iter().filter(|root| root.colour == Colour::Red);
    let undecided = check.roots.iter().filter(|root| is_undecided(root));
    let mut blocks: Vec<_> = red.map(|root| red_root(check, root)).collect();
    blocks.extend(undecided.map(|root| undecided_root(check, root)));
    blocks.push(numbers(check));
    blocks.join("\n")
}

fn is_undecided(root: &Root) -> bool {
    matches!(root.colour, Colour::PossiblyRed | Colour::NotKnown)
}

fn red_root(check: &Check, root: &Root) -> String {
    let graph = &check.project.graph;
    let steps = path(graph, &check.spread.proven, root.row);
    format!(
        "{} is red\n{}",
        graph.function(root.function).name,
        steps_of(graph, steps)
    )
}

fn undecided_root(check: &Check, root: &Root) -> String {
    let name = &check.project.graph.function(root.function).name;
    let lines = check.undecided.iter();
    let lines = lines.filter(|line| line.rows.iter().any(|call| root.below.contains(call)));
    let lines: String = lines.map(undecided_line).collect();
    format!("{name} is undecided\n{lines}")
}

fn undecided_line(line: &Line) -> String {
    let place = format!("    {}:{} ", line.place.file, line.place.line);
    let possible = line.possible.iter();
    let possible: String = possible
        .map(|possible| format!("            {possible}\n"))
        .collect();
    format!(
        "{place}{}\n        calls {}\n{possible}",
        line.text, line.calls
    )
}

fn numbers(check: &Check) -> String {
    let roots = &check.roots;
    let red = roots.iter().filter(|root| root.colour == Colour::Red);
    let (red, undecided) = (
        red.count(),
        roots.iter().filter(|root| is_undecided(root)).count(),
    );
    format!(
        "Workflows: {}. Root functions: {red} red, {undecided} undecided, {} green. Undecided lines: {}.\n",
        check.workflows,
        roots.len() - red - undecided,
        check.undecided.len()
    )
}

fn steps_of(graph: &Graph, steps: Vec<Step>) -> String {
    let steps = steps.into_iter();
    steps
        .map(|step| format!("    {}\n", line(graph, step)))
        .collect()
}

fn line(graph: &Graph, step: Step) -> String {
    let call = graph.call(step.call);
    let caller = graph.function(call.caller);
    let place = match &caller.place {
        Some(place) => format!("{}:{}", place.file, call.line),
        None => caller.name.clone(),
    };
    let choice = if step.choices > 1 {
        format!(", 1 of {}", step.choices)
    } else {
        String::new()
    };
    format!(
        "{place} calls {}{choice}",
        graph.function(step.function).name
    )
}
