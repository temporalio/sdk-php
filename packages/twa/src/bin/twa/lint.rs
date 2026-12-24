use super::USAGE;
use super::print::print;
use std::path::Path;
use std::process::ExitCode;
use twa::{Project, lint, lint_project};

pub(super) fn check_determinism(arguments: &[String]) -> ExitCode {
    let (project, workflow) = match arguments {
        [project] => return check_project_determinism(project),
        [project, workflow] => (project, workflow),
        _ => {
            eprintln!("Usage: {}", USAGE.lines().next_back().unwrap().trim_start());
            return ExitCode::from(2);
        }
    };
    match Project::open(Path::new(project)).and_then(|opened| opened.resolve(workflow)).and_then(|workflow| lint(Path::new(project), &workflow)) {
        Ok(findings) => {
            print(format_args!("{}", serde_json::to_string_pretty(&findings).unwrap_or_default()));
            if findings.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

fn check_project_determinism(project: &str) -> ExitCode {
    match lint_project(Path::new(project)) {
        Ok((findings, unreadable)) => {
            print(format_args!("{}", serde_json::to_string_pretty(&findings).unwrap_or_default()));
            for class in &unreadable {
                eprintln!("{}", class.message);
            }
            if !unreadable.is_empty() {
                ExitCode::from(2)
            } else if findings.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
