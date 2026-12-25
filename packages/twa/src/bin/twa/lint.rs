use super::USAGE;
use super::print::print;
use std::path::Path;
use std::process::ExitCode;
use twa::{LintReport, lint, lint_project};

pub(super) fn lint_command(arguments: &[String]) -> ExitCode {
    let report = match arguments {
        [project] => lint_project(Path::new(project)),
        [project, class] => lint(Path::new(project), class),
        _ => {
            eprintln!("Usage: {}", USAGE.lines().next_back().unwrap().trim_start());
            return ExitCode::from(2);
        }
    };

    match report {
        Ok(report) => shown(&report),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

fn shown(LintReport { findings, not_checked, not_read }: &LintReport) -> ExitCode {
    print(format_args!("{}", serde_json::to_string_pretty(findings).unwrap_or_default()));
    not_checked.iter().for_each(|class| eprintln!("{}:{}: {}", class.file, class.line, class.message));
    show_not_read(not_read);

    match (not_checked.is_empty(), findings.is_empty()) {
        (false, _) => ExitCode::from(2),
        (true, false) => ExitCode::FAILURE,
        (true, true) => ExitCode::SUCCESS,
    }
}

fn show_not_read(calls: &[String]) {
    if !calls.is_empty() {
        eprintln!("Not read: {}. The findings do not contain an effect of these calls.", calls.len());
    }

    calls.iter().for_each(|call| eprintln!("  {call}"));
}
