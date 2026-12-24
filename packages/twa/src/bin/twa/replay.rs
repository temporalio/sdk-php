use super::USAGE;
use super::options::read;
use super::print::print;
use std::path::Path;
use std::process::ExitCode;
use twa::{Project, read_file};

pub(super) fn replay_command(arguments: &[String]) -> ExitCode {
    let mut rest = arguments[1..].to_vec();
    let check = match rest.iter().position(|argument| argument == "--check") {
        Some(index) if index + 1 < rest.len() => rest.drain(index..=index + 1).nth(1),
        Some(_) => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
        None => None,
    };
    let (project, workflow, trace, options) = match &rest[..] {
        [project, workflow, trace] => (project, workflow, trace, None),
        [project, workflow, trace, options] => (project, workflow, trace, Some(options)),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match replay(project, workflow, trace, options, check.as_deref()) {
        Ok((text, equal)) => {
            print(format_args!("{text}"));
            if equal { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

fn replay(project: &str, workflow: &str, trace: &str, options: Option<&String>, check: Option<&str>) -> Result<(String, bool), Box<dyn std::error::Error>> {
    let options = read(options)?;
    let file = serde_json::from_slice(&read_file(Path::new(trace))?)?;

    let project = Project::open(Path::new(project))?;
    Ok(twa::replay(&project, &project.resolve(workflow)?, &options, &file, check)?)
}
