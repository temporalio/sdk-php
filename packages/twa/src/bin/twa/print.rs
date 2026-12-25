use std::io::{ErrorKind, Write};
use std::process::ExitCode;

const CLOSED_OUTPUT: i32 = 141;

pub(super) fn print(text: std::fmt::Arguments) {
    if let Err(error) = writeln!(std::io::stdout(), "{text}") {
        twa::shutdown();
        if error.kind() != ErrorKind::BrokenPipe {
            eprintln!("The tool cannot write its report to the standard output: {error}. Give a standard output that accepts the report.");
            std::process::exit(2);
        }
        std::process::exit(CLOSED_OUTPUT);
    }
}

pub(super) fn answered(answer: &serde_json::Value) -> ExitCode {
    match answer.as_bool() {
        Some(true) => ExitCode::SUCCESS,
        Some(false) => ExitCode::FAILURE,
        None => ExitCode::from(3),
    }
}
