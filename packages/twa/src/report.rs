use crate::baseline::{FILE, Outdated, Review};
use crate::check::{Check, Root};
use crate::graph::{Colour, Graph, Step, path, path_of_call};
use crate::lines::Line;

pub fn report(check: &Check, review: &Review, roots: &[Root]) -> String {
    let red = roots.iter().filter(|root| root.colour == Colour::Red);
    let undecided = roots.iter().filter(|root| is_undecided(root));
    let mut blocks: Vec<_> = red.map(|root| red_root(check, root)).collect();
    blocks.extend(undecided.map(|root| undecided_root(check, root)));
    blocks.extend(review.wrong.iter().map(|line| wrong(check, line)));
    blocks.extend(review.outdated.iter().map(outdated));
    blocks.push(numbers(check, review, roots));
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
    let lines: String = root.new.iter().map(|line| undecided_line(line)).collect();
    format!("{name} is undecided\n{lines}")
}

fn undecided_line(line: &Line) -> String {
    let place = format!("    {}:{} ", line.place.file, line.place.line);
    let entry = &line.entry;
    let possible = entry.possible.iter();
    let possible: String = possible
        .map(|possible| format!("            {possible}\n"))
        .collect();
    format!(
        "{place}{}\n        calls {}\n{possible}",
        entry.line, entry.calls
    )
}

fn wrong(check: &Check, line: &Line) -> String {
    let graph = &check.project.graph;
    let steps = path_of_call(graph, &check.spread.proven, line.rows[0]);
    let entry = &line.entry;
    format!(
        "{FILE} trusts a red call: {} {}\n    {}\n{}",
        entry.file,
        entry.function,
        entry.line,
        steps_of(graph, steps)
    )
}

fn outdated(outdated: &Outdated) -> String {
    let entry = &outdated.entry;
    format!(
        "{FILE} has an outdated entry: {} {}\n    {}\n        calls {}\n        count {}, now {}\n",
        entry.file,
        entry.function,
        entry.line,
        entry.calls,
        entry.count,
        entry.count - outdated.left
    )
}

fn numbers(check: &Check, review: &Review, roots: &[Root]) -> String {
    let red = roots.iter().filter(|root| root.colour == Colour::Red);
    let (red, undecided) = (
        red.count(),
        roots.iter().filter(|root| is_undecided(root)).count(),
    );
    format!(
        "Workflows: {}. Root functions: {red} red, {undecided} undecided, {} green. Undecided lines: {} new, {} trusted. Outdated entries: {}.\n",
        check.workflows.count,
        roots.len() - red - undecided,
        review.new.len(),
        review.trusted.len(),
        review.outdated.len()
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
