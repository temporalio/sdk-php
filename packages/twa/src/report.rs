use crate::baseline::{Entry, FILE, Incomplete, Outdated};
use crate::check::{Answers, Check, Root};
use crate::graph::{Called, Colour, Graph, Step, path, path_through};
use crate::lines::Line;
use crate::temporal::infected::{self, Kind};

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
    let old = by_hand.outdated.iter().chain(&review.outdated);
    blocks.extend(old.map(outdated));
    blocks.push(numbers(check, answers));
    blocks.join("\n")
}

fn is_undecided(root: &Root) -> bool {
    matches!(root.colour, Colour::PossiblyRed | Colour::NotKnown)
}

fn red_root(check: &Check, root: &Root) -> String {
    let graph = &check.project.graph;
    let steps = path(graph, &check.look.spread.proven, root.row);
    format!(
        "{} is red\n{}",
        graph.function(root.function).name,
        steps_of(check, "    ", &steps)
    )
}

fn undecided_root(check: &Check, root: &Root) -> String {
    let name = &check.project.graph.function(root.function).name;
    let lines = root.new.iter();
    let lines: String = lines.map(|line| undecided_line(check, line)).collect();
    format!("{name} is undecided\n{lines}")
}

fn undecided_line(check: &Check, line: &Line) -> String {
    let graph = &check.project.graph;
    let steps = path_through(graph, &check.look.spread.possible, &line.causes);
    let steps = match steps.as_slice() {
        [step] if matches!(step.called, Called::NotKnown(_)) => &[],
        steps => steps,
    };
    let entry = &line.entry;
    format!(
        "    {}:{} {}\n        calls {}\n{}{}",
        line.place.file,
        line.place.line,
        entry.line,
        entry.calls,
        targets(&entry.possible),
        steps_of(check, "        ", steps)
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
    format!(
        "Workflows: {}. Root functions: {red} red, {undecided} undecided, {} green. Undecided lines: {} new, {} trusted. Red lines: {} trusted. Outdated entries: {}.\n",
        check.workflows.count,
        roots.len() - red - undecided,
        review.new.len(),
        review.trusted.len(),
        by_hand.trusted.len(),
        by_hand.outdated.len() + review.outdated.len()
    )
}

fn steps_of(check: &Check, indent: &str, steps: &[Step]) -> String {
    let graph = &check.project.graph;
    let lines = steps.iter().map(|step| {
        let kind = kind_of(check, step);
        let verb = match kind {
            Some(Kind::StaticState) => "reads",
            _ => "calls",
        };
        let kind = kind.map_or(String::new(), |kind| format!(" ({})", kind.name()));
        format!("{indent}{}{kind}\n", line(graph, step, verb))
    });
    lines.collect()
}

fn kind_of(check: &Check, step: &Step) -> Option<Kind> {
    let Called::Function { function, .. } = step.called else {
        return None;
    };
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
