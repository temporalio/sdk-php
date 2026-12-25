mod callables;
mod callbacks;
mod clock;
mod dropped_promise;
mod environment;
mod input_and_output;
mod locks;
mod messages;
mod random;
mod reached;
mod receivers;
mod replay;
mod shared_state;

use std::path::Path;
use twa_lint::{Placed, lint_class};

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/php");

#[derive(Debug, PartialEq, Eq)]
struct Place {
    construct: String,
    reason: String,
    file: String,
    line: u32,
    column: u32,
    start: u32,
    end: u32,
    chain: Vec<String>,
}

impl From<Placed> for Place {
    fn from(Placed { finding, position }: Placed) -> Self {
        let reason = if finding.unknown.is_some() { format!("possible {}", finding.reason) } else { finding.reason.into() };

        Self {
            construct: finding.construct,
            reason,
            file: finding.file,
            line: finding.line,
            column: position.column,
            start: position.start,
            end: position.end,
            chain: finding.chain,
        }
    }
}

fn placed(workflow: &str) -> Vec<Placed> {
    let report = lint_class(Path::new(PROJECT), &format!("App\\Lint\\{workflow}")).unwrap_or_else(|error| panic!("{error}"));

    report.classes.into_iter().flat_map(|class| class.findings).collect()
}

fn findings(workflow: &str) -> Vec<Place> {
    placed(workflow).into_iter().map(Place::from).collect()
}

fn system_findings(reason: &str) -> Vec<Place> {
    findings("SystemWorkflow").into_iter().filter(|finding| finding.reason == reason).collect()
}

fn found(workflow: &str, construct: &str, reason: &str, place: [u32; 4]) -> Place {
    found_in(workflow, construct, reason, place, &[])
}

fn found_in(workflow: &str, construct: &str, reason: &str, [line, column, start, end]: [u32; 4], calls: &[&str]) -> Place {
    let mut chain = vec![format!("App\\Lint\\{workflow}::run")];
    chain.extend(calls.iter().map(|call| call.to_string()));

    Place { construct: construct.into(), reason: reason.into(), file: format!("workflows/Lint/{workflow}.php"), line, column, start, end, chain }
}
