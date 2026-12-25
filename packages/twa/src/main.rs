mod arguments;
mod json;
mod print;
mod text;

use arguments::Arguments;
use json::json;
use print::print;
use std::process::ExitCode;
use text::text;
use twa_lint::{ProjectReport, lint_class, lint_project};

const STOPPED: u8 = 2;

fn main() -> ExitCode {
    match command() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(STOPPED)
        }
    }
}

fn command() -> Result<ExitCode, String> {
    let Arguments { project, class, is_json } = Arguments::of(std::env::args().skip(1))?;
    let report = class.map_or_else(|| lint_project(&project), |class| lint_class(&project, &class))?;
    let shown = if is_json { format!("{:#}", json(&report)) } else { text(&report) };
    print(&shown);
    report.not_checked.iter().for_each(|own| eprintln!("{}:{}: {own}", own.file, own.line));

    Ok(code(&report))
}

fn code(report: &ProjectReport) -> ExitCode {
    let has_a_finding = report.classes.iter().any(|own| !own.findings.is_empty());

    match (report.not_checked.is_empty(), has_a_finding) {
        (false, _) => ExitCode::from(STOPPED),
        (true, true) => ExitCode::FAILURE,
        (true, false) => ExitCode::SUCCESS,
    }
}
