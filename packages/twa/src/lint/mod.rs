mod arguments;
mod assignments;
mod blocking_sleep;
mod body;
mod branches;
mod calls;
mod declarations;
mod dropped_promise;
mod environment;
mod file;
mod index;
mod input_output;
mod lost_message;
mod network;
mod object_identity;
mod output;
mod process;
mod process_end;
mod random_value;
mod reach;
mod replay;
mod rule;
mod shared_state;
mod stale_lock;
mod unbound_handler;
mod walk;
mod wall_clock;

use crate::error::{Error, Result, caught};
use crate::project::Project;
pub(crate) use reach::lint_class;
pub(crate) use rule::outside_effect;
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

const WORKFLOW: &str = "Temporal\\Workflow";
const WORKFLOW_METHOD: &str = "Temporal\\Workflow\\WorkflowMethod";
const HANDLERS: [&str; 5] = [
    WORKFLOW_METHOD,
    "Temporal\\Workflow\\SignalMethod",
    "Temporal\\Workflow\\UpdateMethod",
    "Temporal\\Workflow\\UpdateValidatorMethod",
    "Temporal\\Workflow\\QueryMethod",
];
const CONSTRUCTOR: &str = "__construct";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub construct: String,
    pub reason: String,
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub start: u32,
    pub end: u32,
    pub chain: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ClassFinding {
    pub class: String,
    #[serde(flatten)]
    pub finding: Finding,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreadable {
    pub file: String,
    pub line: u32,
    pub message: String,
}

type Workflow = (String, (PathBuf, Option<Error>));

pub fn lint_project(directory: &Path) -> Result<(Vec<ClassFinding>, Vec<Unreadable>)> {
    let project = Project::open(directory)?;
    let workflows: Vec<Workflow> = project.workflows()?.into_iter().collect();
    let mut findings = vec![];
    let mut unreadable = vec![];
    let mut reported = HashSet::new();
    for ((class, (file, refused)), result) in workflows.iter().zip(lint_classes(&project, &workflows)) {
        match result {
            Ok(items) => {
                for finding in items {
                    if reported.insert((finding.file.clone(), finding.line, finding.construct.clone())) {
                        findings.push(ClassFinding { class: class.clone(), finding });
                    }
                }
            }
            Err(error) => {
                let line = match refused {
                    Some(Error::Unsupported { line, .. }) => *line,
                    _ => project.class(class).map_or(1, |class| class.line),
                };
                let message = format!("{}.", error.to_string().trim_end_matches('.'));
                unreadable.push(Unreadable { file: file.to_string_lossy().into_owned(), line, message });
            }
        }
    }

    Ok((findings, unreadable))
}

pub fn lint(directory: &Path, workflow: &str) -> Result<Vec<Finding>> {
    lint_class(&Project::open(directory)?, workflow)
}

fn lint_classes(project: &Project, workflows: &[Workflow]) -> Vec<Result<Vec<Finding>>> {
    let index = project.index();
    let results: Vec<_> = workflows.iter().map(|_| OnceLock::new()).collect();
    let next = AtomicUsize::new(0);
    thread::scope(|scope| {
        for _ in 0..thread::available_parallelism().map_or(1, |count| count.get()).min(workflows.len()) {
            scope.spawn(|| {
                while let Some(((class, (_, refused)), result)) = {
                    let number = next.fetch_add(1, Ordering::Relaxed);
                    workflows.get(number).zip(results.get(number))
                } {
                    result.get_or_init(|| match refused {
                        Some(error) => Err(error.clone()),
                        None => caught(|| lint_class(&Project::from_index(index.clone()), class)),
                    });
                }
            });
        }
    });

    results.into_iter().filter_map(OnceLock::into_inner).collect()
}
