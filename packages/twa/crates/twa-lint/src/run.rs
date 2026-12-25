use crate::caught::caught;
use crate::class::checked;
use crate::named::named;
use crate::not_checked::NotChecked;
use crate::project::{ClassReport, Placed, ProjectReport};
use crate::report::{Finding, Report};
use std::collections::HashMap;
use std::fs;
use std::panic::resume_unwind;
use std::path::Path;
use std::thread;
use twa_php::index::Index;
use twa_php::position::position;
use twa_temporal::project;
use twa_temporal::workflow::Workflow;

const STACK_SIZE: usize = 256 * 1024 * 1024;

pub fn lint_project(directory: &Path) -> Result<ProjectReport, String> {
    on_a_large_stack(|| {
        let index = project::open(directory)?;
        let mut classes = index.project_classes();
        classes.sort();
        let mut report = report(directory, &index, &classes);
        report.not_checked.extend(index.unread_files().into_iter().map(|(file, reason)| NotChecked::unread_file(file.to_string(), reason)));

        Ok(report)
    })
}

pub fn lint_class(directory: &Path, class: &str) -> Result<ProjectReport, String> {
    on_a_large_stack(|| {
        let index = project::open(directory)?;
        let class = named(&index, class)?;
        if matches!(Workflow::of(&index, &class), Ok(None)) && !Workflow::is_without_start(&index, &class) {
            return Err(format!("The class {class} is not a workflow. Give a class that PHP can create and that has the attribute #[WorkflowInterface]."));
        }

        Ok(report(directory, &index, &[class]))
    })
}

fn on_a_large_stack<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    thread::scope(|scope| {
        let worker = thread::Builder::new().stack_size(STACK_SIZE).spawn_scoped(scope, work).expect("the system gives a thread");

        worker.join().unwrap_or_else(|panic| resume_unwind(panic))
    })
}

fn report(directory: &Path, index: &Index, classes: &[String]) -> ProjectReport {
    let mut report = ProjectReport { classes: vec![], not_checked: vec![] };
    let mut sources = HashMap::new();
    for class in classes {
        let own = caught(|| checked(index, class).map(|own| own.map(|own| placed(directory, class, own, &mut sources))));
        match own.unwrap_or_else(|error| Err(NotChecked::stopped(index, class, error))) {
            Ok(own) => report.classes.extend(own),
            Err(not_checked) => report.not_checked.push(not_checked),
        }
    }

    report
}

fn placed(directory: &Path, class: &str, report: Report, sources: &mut HashMap<String, Vec<u8>>) -> ClassReport {
    let mut placed = |finding: Finding| {
        let source = sources.entry(finding.file.clone()).or_insert_with(|| fs::read(directory.join(&finding.file)).expect("a file that the index read"));
        let position = position(source, finding.line, &finding.construct);

        Placed { finding, position }
    };
    let mut findings: Vec<_> = report.findings.into_iter().map(&mut placed).collect();
    findings.sort_by(|left, right| (&left.finding.file, left.position.start).cmp(&(&right.finding.file, right.position.start)));

    ClassReport { class: class.into(), findings, not_read: report.not_read }
}
