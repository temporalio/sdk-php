use crate::error::{Error, Result, caught, read_file};
use serde::Serialize;
use std::collections::HashMap;
use std::panic::resume_unwind;
use std::path::Path;
use std::thread;
use twa_ir::graph::Name;
use twa_model::lint::{Finding as Found, NotChecked, ProjectReport};
use twa_model::project;
use twa_model::workflow::Workflow;
use twa_php::index::Index;
use twa_php::index::missing::Missing;
use twa_php::position::position;

const STACK_SIZE: usize = 256 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub class: String,
    pub construct: String,
    pub reason: &'static str,
    pub message: &'static str,
    pub possible: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub through: Option<String>,
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub start: u32,
    pub end: u32,
    pub chain: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreadable {
    pub file: String,
    pub line: u32,
    pub message: String,
}

#[derive(Debug)]
pub struct LintReport {
    pub findings: Vec<Finding>,
    pub not_checked: Vec<Unreadable>,
    pub not_read: Vec<String>,
}

pub fn lint_project(directory: &Path) -> Result<LintReport> {
    on_a_large_stack(|| {
        let index = open(directory)?;
        let mut classes = index.project_classes();
        classes.sort();
        let mut linted = report(directory, ProjectReport::joined(classes.iter().map(|class| lint_class(&index, class))))?;
        let unread =
            |(file, error): (Name, String)| Unreadable { file: file.to_string(), line: 1, message: format!("The tool cannot read the file: {error}.") };
        linted.not_checked.extend(index.unread_files().into_iter().map(unread));

        Ok(linted)
    })
}

pub fn lint(directory: &Path, class: &str) -> Result<LintReport> {
    on_a_large_stack(|| lint_named(directory, class))
}

fn lint_named(directory: &Path, class: &str) -> Result<LintReport> {
    let index = open(directory)?;
    let name = named(&index, class)?;
    if matches!(Workflow::of(&index, &name), Ok(None)) && !Workflow::is_without_start(&index, &name) {
        return Err(Error::Project(format!(
            "The class {name} is not a workflow. Give a class that PHP can create and that has the attribute #[WorkflowInterface]."
        )));
    }

    report(directory, lint_class(&index, &name))
}

pub(crate) fn lint_each(directory: &Path, classes: &[&str]) -> Result<Vec<LintReport>> {
    on_a_large_stack(|| {
        let index = open(directory)?;

        classes.iter().map(|class| report(directory, lint_class(&index, class))).collect()
    })
}

fn on_a_large_stack<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    thread::scope(|scope| {
        let worker = thread::Builder::new().stack_size(STACK_SIZE).spawn_scoped(scope, work).expect("the system gives a thread");

        worker.join().unwrap_or_else(|panic| resume_unwind(panic))
    })
}

fn lint_class(index: &Index, class: &str) -> ProjectReport {
    let stopped = |error: Error| ProjectReport { not_checked: vec![NotChecked::new(index, class, error.to_string())], ..ProjectReport::default() };

    caught(|| Ok(twa_model::lint::lint_class(index, class))).unwrap_or_else(stopped)
}

fn open(directory: &Path) -> Result<Index> {
    project::open(directory).map_err(Error::Project)
}

fn named(index: &Index, class: &str) -> Result<String> {
    let name = class.strip_prefix('\\').unwrap_or(class);
    if name.contains('/') {
        return Err(Error::with_slashes(name));
    }

    match index.class(name) {
        Ok(class) => Ok(class.name().to_string()),
        Err(Missing::Absent(absent)) if *absent == *name => Err(Error::absent_class(name, &workflows(index).iter().map(String::as_str).collect::<Vec<_>>())),
        Err(_) => Ok(name.into()),
    }
}

fn workflows(index: &Index) -> Vec<String> {
    index.project_classes().into_iter().filter(|class| matches!(Workflow::of(index, class), Ok(Some(_)))).collect()
}

fn report(directory: &Path, report: ProjectReport) -> Result<LintReport> {
    let ProjectReport { findings, not_checked, not_read } = report;
    let mut sources = HashMap::new();
    let mut placed = vec![];
    for (class, found) in findings {
        let source = match sources.get(&found.file) {
            Some(source) => source,
            None => sources.entry(found.file.clone()).or_insert(read_file(&directory.join(&*found.file))?),
        };
        placed.push(finding(class, found, source));
    }

    placed.sort_by(|left, right| (&left.file, left.start).cmp(&(&right.file, right.start)));

    Ok(LintReport {
        findings: placed,
        not_checked: not_checked
            .iter()
            .map(|class| Unreadable {
                file: class.file.to_string(),
                line: class.line,
                message: format!("The class {} is not checked: {}.", class.class, class.reason),
            })
            .collect(),
        not_read: not_read.iter().map(ToString::to_string).collect(),
    })
}

fn finding(class: String, found: Found, source: &[u8]) -> Finding {
    let Found { construct, reason, message, file, line, chain, unknown } = found;
    let place = position(source, line, &construct);

    Finding {
        class,
        construct,
        reason,
        message,
        possible: unknown.is_some(),
        through: unknown.map(|unknown| unknown.to_string()),
        file: file.to_string(),
        line,
        column: place.column,
        start: place.start,
        end: place.end,
        chain: chain.iter().map(ToString::to_string).collect(),
    }
}
