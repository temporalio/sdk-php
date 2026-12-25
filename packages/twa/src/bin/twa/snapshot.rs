use super::USAGE;
use super::print::print;
use std::path::Path;
use std::process::ExitCode;
use twa::Project;

pub(super) fn snapshot_command(arguments: &[String]) -> ExitCode {
    let [_, project, class, file, options @ ..] = arguments else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    if options.len() > 1 {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let written = Project::open(Path::new(project)).and_then(|project| {
        let class = project.resolve(class)?;
        Ok((project.snapshot(&class, Path::new(file), options.first().map(Path::new))?, class))
    });
    match written {
        Ok((commands, class)) => {
            print(format_args!("The tool wrote the snapshot of {class} with {commands} commands to {file}."));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
