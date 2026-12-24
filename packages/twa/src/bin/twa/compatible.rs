use super::options::{limited, read};
use super::output::owned;
use super::print::{answered, print};
use super::{CHECK_SECONDS, USAGE};
use std::path::Path;
use std::process::ExitCode;
use twa::Project;

pub(super) fn compatible_command(arguments: &[String]) -> ExitCode {
    let result = match &arguments[1..] {
        [flag, file, project, class, output] if flag == "--snapshot" => {
            owned(project, output, || Ok(Project::compatible_snapshot(Path::new(file), Path::new(project), class, Path::new(output), CHECK_SECONDS)?))
        }
        [flag, reference, project, class, output, options @ ..] if flag == "--against" && options.len() <= 1 => read(options.first()).and_then(|world| {
            owned(project, output, || Ok(Project::compatible_against(Path::new(project), reference, class, limited(world), Path::new(output))?))
        }),
        [project, old, new, output, options @ ..] if project != "--against" && project != "--snapshot" && options.len() <= 1 => {
            read(options.first()).and_then(|world| {
                owned(project, output, || {
                    let project = Project::open(Path::new(project))?;
                    Ok(twa::compatible(&project, &project.resolve(old)?, &project.resolve(new)?, limited(world), Path::new(output))?)
                })
            })
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(report) => {
            print(format_args!("{report}"));
            answered(&report["compatible"])
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
