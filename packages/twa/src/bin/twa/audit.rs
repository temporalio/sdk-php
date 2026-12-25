use super::USAGE;
use super::limits::limits;
use super::output::owned;
use super::print::print;
use std::path::Path;
use std::process::ExitCode;

const AUDIT_SECONDS: u64 = 20;
const AUDIT_MEMORY: u32 = 1024;
const NOTHING_CHECKED: &str = "The audit checked no class, because the tool refused each workflow class. Read the error of each class in the report.";

pub(super) fn audit_command(arguments: &[String]) -> ExitCode {
    let (paths, seconds, memory) = match limits(&arguments[1..]) {
        Ok(limits) => limits,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let (flags, paths): (Vec<_>, Vec<_>) = paths.iter().partition(|argument| argument.starts_with("--"));
    let [project, output] = &paths[..] else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let (seconds, memory) = (seconds.unwrap_or(AUDIT_SECONDS), memory.unwrap_or(AUDIT_MEMORY));
    match owned(project, output, || Ok(twa::audit(Path::new(project), Path::new(output), seconds, memory)?)) {
        Ok((report, text)) => {
            if flags.iter().any(|flag| *flag == "--text") {
                print(format_args!("{text}"));
            } else {
                print(format_args!("{report}"));
            }
            let summary = &report["summary"];
            let verdicts = || {
                report["classes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|class| class["outcomes"].as_array().into_iter().flatten())
                    .map(|outcome| &outcome["verdict"])
            };
            if summary["violated"] != 0 || summary["findings"] != 0 {
                ExitCode::FAILURE
            } else if summary["checked"] == 0 {
                eprintln!("{NOTHING_CHECKED}");
                ExitCode::from(2)
            } else if verdicts().any(|verdict| verdict == "error") {
                ExitCode::from(2)
            } else if verdicts().any(|verdict| verdict == "undetermined" || verdict == "possible") {
                ExitCode::from(3)
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
