use super::USAGE;
use super::options::{limited, read};
use super::output::owned;
use super::print::{answered, print};
use std::path::Path;
use std::process::ExitCode;
use twa::{Project, read_file};

pub(super) fn conform_command(arguments: &[String]) -> ExitCode {
    let [_, project, workflow, output, options, history] = arguments else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match owned(project, output, || conform(project, workflow, output, options, history)) {
        Ok(report) => {
            print(format_args!("{report}"));
            answered(&report["conforms"])
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

fn conform(project: &str, workflow: &str, output: &str, options: &String, history: &str) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let options = limited(read(Some(options))?);
    let history = serde_json::from_slice(&read_file(Path::new(history))?)?;

    let project = Project::open(Path::new(project))?;
    Ok(twa::conform(&project, &project.resolve(workflow)?, &options, Path::new(output), &history)?)
}
