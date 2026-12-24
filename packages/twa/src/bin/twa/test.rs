use super::limits::limits;
use super::output::owned;
use super::print::print;
use super::{CHECK_SECONDS, USAGE};
use std::path::Path;
use std::process::ExitCode;

pub(super) fn test_command(arguments: &[String]) -> ExitCode {
    let (rest, seconds, memory) = match limits(&arguments[1..]) {
        Ok(limits) => limits,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let (flags, paths): (Vec<_>, Vec<_>) = rest.iter().partition(|argument| argument.starts_with("--"));
    let [project, rules, output] = &paths[..] else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match owned(project, output, || {
        Ok(twa::test(
            Path::new(project),
            Path::new(rules),
            Path::new(output),
            flags.iter().any(|flag| *flag == "--run"),
            Some(seconds.unwrap_or(CHECK_SECONDS)),
            memory,
        )?)
    }) {
        Ok(report) => {
            if flags.iter().any(|flag| *flag == "--text") {
                print(format_args!("{}", report.text()));
            } else {
                print(format_args!("{}", report.json()));
            }
            ExitCode::from(report.exit_code())
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
