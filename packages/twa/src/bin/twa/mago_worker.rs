use super::USAGE;
use std::path::Path;
use std::process::ExitCode;

pub(super) fn mago_worker_command(arguments: &[String]) -> ExitCode {
    let [_, project] = arguments else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match twa::serve_mago(Path::new(project)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
