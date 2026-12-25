use super::USAGE;
use super::convert::convert;
use super::options::{limited, read};
use super::output::owned;
use super::print::print;
use std::path::Path;
use std::process::ExitCode;
use twa::{Classed, ModelOptions, Project, Verdict};

pub(super) fn check_command(arguments: &[String]) -> ExitCode {
    let (check, text, rest) = match arguments {
        [command, flag, rest @ ..] if command == "check" && flag == "--text" => (true, true, rest),
        [command, rest @ ..] if command == "check" => (true, false, rest),
        rest => (false, false, rest),
    };
    let (project, workflow, output, options) = match rest {
        [project, workflow, output] => (project, workflow, output, None),
        [project, workflow, output, options] => (project, workflow, output, Some(options)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = read(options).and_then(|options| {
        owned(project, output, || match check {
            true => run(project, workflow, limited(options), output, text),
            false => convert(project, workflow, &options, output),
        })
    });
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

fn run(project: &str, workflow: &str, mut options: ModelOptions, output: &str, text: bool) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let project = Project::open(Path::new(project))?;
    let workflow = &project.resolve(workflow)?;
    let outcomes = twa::check(&project, workflow, &options, Path::new(output))?;
    if text {
        if let Some(outcome) = outcomes.iter().find(|outcome| !outcome.trace.is_empty()) {
            options.arguments = outcome.start_arguments(&project, workflow, &options)?;
        }
        print(format_args!("{}", twa::report(workflow, &options, &outcomes)));
    } else {
        let classed: Vec<_> = outcomes.iter().map(|outcome| Classed { class: workflow, outcome }).collect();
        print(format_args!("{}", serde_json::to_string_pretty(&classed)?));
    }
    Ok(if outcomes.iter().any(|outcome| matches!(outcome.verdict, Verdict::Violated | Verdict::Vacuous)) {
        ExitCode::FAILURE
    } else if outcomes.iter().any(|outcome| outcome.verdict == Verdict::Error) {
        ExitCode::from(2)
    } else if outcomes.iter().any(|outcome| matches!(outcome.verdict, Verdict::Undetermined | Verdict::Possible)) {
        ExitCode::from(3)
    } else {
        ExitCode::SUCCESS
    })
}
