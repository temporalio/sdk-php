mod groups;
mod line;
mod method;
mod steps;
mod told;

use crate::baseline::{ByHand, Entry, FILE, Incomplete, Outdated};
use crate::check::{Answers, Check, Root};
use crate::graph::{Colour, path_through};
use crate::lines::Line;
use method::Methods;
use std::collections::BTreeSet;
use steps::rows;
use told::ToldSteps;

pub fn report(check: &Check, answers: &Answers) -> String {
    let Answers {
        by_hand,
        review,
        roots,
    } = answers;
    let red = roots.iter().filter(|root| root.colour == Colour::Red);
    let undecided = roots.iter().filter(|root| is_undecided(root));
    let mut methods = Methods::new(check);
    let roots = red.chain(undecided);
    let mut blocks: Vec<_> = roots.map(|root| methods.block(root)).collect();
    let wrong_lines = review.wrong.iter();
    blocks.extend(wrong_lines.map(|line| wrong(check, &mut methods.steps, line)));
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

fn wrong(check: &Check, told: &mut ToldSteps, line: &Line) -> String {
    let graph = &check.program.graph;
    let steps = path_through(graph, &check.look.spread.proven, &line.causes);
    let steps = told.steps(&rows(check, &steps));
    format!(
        "{FILE} trusts a red call: {}{}",
        place_of(&line.entry),
        indented("    ", &steps)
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
    indented("            ", targets)
}

fn indented(indent: &str, lines: &[impl AsRef<str>]) -> String {
    let lines = lines.iter();
    lines
        .map(|line| format!("{indent}{}\n", line.as_ref()))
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
        check.program.workflows.count,
        roots.len() - red - undecided,
        review.new.len(),
        review.trusted.len(),
        red_lines.len(),
        by_hand.trusted.len(),
        by_hand.outdated.len() + review.outdated.len()
    )
}
