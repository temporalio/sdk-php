mod red;

use crate::baseline::{ByHand, Entry, FILE, Incomplete, Outdated};
use crate::check::{Answers, Check, Root};
use crate::graph::{Called, Colour, FunctionId, Graph, Step, path_through};
use crate::lines::Line;
use crate::temporal::infected::{self, Kind};
use red::red_root;
use std::collections::BTreeSet;

pub fn report(check: &Check, answers: &Answers) -> String {
    let Answers {
        by_hand,
        review,
        roots,
    } = answers;
    let red = roots.iter().filter(|root| root.colour == Colour::Red);
    let undecided = roots.iter().filter(|root| is_undecided(root));
    let mut blocks: Vec<_> = red.map(|root| red_root(check, root)).collect();
    blocks.extend(undecided.map(|root| undecided_root(check, root)));
    blocks.extend(review.wrong.iter().map(|line| wrong(check, line)));
    blocks.extend(by_hand.incomplete.iter().map(incomplete));
    let wrong_calls = by_hand.outdated.iter();
    blocks.extend(wrong_calls.map(|old| outdated(old) + &calls_of_line(&old.entry, by_hand)));
    blocks.extend(review.outdated.iter().map(outdated));
    blocks.push(numbers(check, answers));
    blocks.join("\n")
}

fn is_undecided(root: &Root) -> bool {
    matches!(root.colour, Colour::PossiblyRed | Colour::NotKnown)
}

fn undecided_root(check: &Check, root: &Root) -> String {
    let name = &check.project.graph.function(root.function).name;
    format!("{name} is undecided\n{}", undecided_lines(check, root))
}

fn undecided_lines(check: &Check, root: &Root) -> String {
    let lines = root.new.iter();
    lines.map(|line| undecided_line(check, line)).collect()
}

fn undecided_line(check: &Check, line: &Line) -> String {
    let graph = &check.project.graph;
    let steps = path_through(graph, &check.look.spread.possible, &line.causes);
    let steps = match steps.as_slice() {
        [step] if matches!(step.called, Called::NotKnown(_)) => &[],
        steps => steps,
    };
    let steps = steps_of(check, "        ", steps);
    shown(line, "", &line.entry.possible, &steps)
}

fn shown(line: &Line, function: &str, called: &[String], below: &str) -> String {
    let entry = &line.entry;
    format!(
        "    {}:{} {}\n{function}        calls {}\n{}{below}",
        line.place.file,
        line.place.line,
        entry.line,
        entry.calls,
        targets(called)
    )
}

fn wrong(check: &Check, line: &Line) -> String {
    let graph = &check.project.graph;
    let steps = path_through(graph, &check.look.spread.proven, &line.causes);
    format!(
        "{FILE} trusts a red call: {}{}",
        place_of(&line.entry),
        steps_of(check, "    ", &steps)
    )
}

fn incomplete(incomplete: &Incomplete) -> String {
    let entry = &incomplete.line.entry;
    format!(
        "{FILE} does not name each red target: {}        calls {}\n{}",
        place_of(entry),
        entry.calls,
        targets(&incomplete.absent)
    )
}

fn outdated(outdated: &Outdated) -> String {
    let entry = &outdated.entry;
    format!(
        "{FILE} has an outdated entry: {}        calls {}\n        count {}, now {}\n",
        place_of(entry),
        entry.calls,
        entry.count,
        entry.count - outdated.left
    )
}

fn calls_of_line(entry: &Entry, by_hand: &ByHand) -> String {
    let lines = by_hand.without_an_entry.iter();
    let lines = lines.filter(|line| line.entry.has_the_line_of(entry));
    lines
        .map(|line| format!("        the line calls {}\n", line.entry.calls))
        .collect()
}

fn place_of(entry: &Entry) -> String {
    format!("{} {}\n    {}\n", entry.file, entry.function, entry.line)
}

fn targets(targets: &[impl AsRef<str>]) -> String {
    let targets = targets.iter();
    targets
        .map(|target| format!("            {}\n", target.as_ref()))
        .collect()
}

fn numbers(check: &Check, answers: &Answers) -> String {
    let Answers {
        by_hand,
        review,
        roots,
    } = answers;
    let red = roots.iter().filter(|root| root.colour == Colour::Red);
    let (red, undecided) = (
        red.count(),
        roots.iter().filter(|root| is_undecided(root)).count(),
    );
    let red_lines = roots.iter().flat_map(|root| &root.red);
    let red_lines: BTreeSet<_> = red_lines.map(|red| &red.line.rows).collect();
    format!(
        "Workflows: {}. Root functions: {red} red, {undecided} undecided, {} green. Undecided lines: {} new, {} trusted. Red lines: {} new, {} trusted. Outdated entries: {}.\n",
        check.workflows.count,
        roots.len() - red - undecided,
        review.new.len(),
        review.trusted.len(),
        red_lines.len(),
        by_hand.trusted.len(),
        by_hand.outdated.len() + review.outdated.len()
    )
}

fn steps_of(check: &Check, indent: &str, steps: &[Step]) -> String {
    let graph = &check.project.graph;
    let lines = steps.iter().map(|step| {
        let kind = match step.called {
            Called::Function { function, .. } => kind_of(check, function),
            Called::NotKnown(_) => None,
        };
        let verb = match kind {
            Some(Kind::StaticState) => "reads",
            _ => "calls",
        };
        let kind = kind_in_brackets(kind);
        format!("{indent}{}{kind}\n", line(graph, step, verb))
    });
    lines.collect()
}

fn kind_in_brackets(kind: Option<Kind>) -> String {
    kind.map_or(String::new(), |kind| format!(" ({})", kind.name()))
}

fn kind_of(check: &Check, function: FunctionId) -> Option<Kind> {
    let is_infected = check.infected.contains(&function);
    let kind = is_infected.then(|| infected::kind_of(check.project, function));
    kind.flatten()
}

fn line(graph: &Graph, step: &Step, verb: &str) -> String {
    let call = graph.call(step.call);
    let caller = graph.function(call.caller);
    let place = match &caller.place {
        Some(place) => format!("{}:{}", place.file, call.line),
        None => caller.name.clone(),
    };
    match step.called {
        Called::Function { function, choices } => {
            let choice = if choices > 1 {
                format!(", 1 of {choices}")
            } else {
                String::new()
            };
            format!("{place} {verb} {}{choice}", graph.function(function).name)
        }
        Called::NotKnown(reason) if call.name.is_empty() => {
            format!("{place} calls a function: {reason}")
        }
        Called::NotKnown(reason) => format!("{place} calls {}: {reason}", call.name),
    }
}
