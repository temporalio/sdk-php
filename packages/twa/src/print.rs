use std::io::{ErrorKind, Write, stdout};
use std::process::exit;

const CLOSED_OUTPUT: i32 = 141;

pub fn print(text: &str) {
    let Err(error) = writeln!(stdout(), "{text}") else { return };
    if error.kind() == ErrorKind::BrokenPipe {
        exit(CLOSED_OUTPUT);
    }
    eprintln!("The tool cannot write its report to the standard output: {error}. Give a standard output that accepts the report.");
    exit(super::STOPPED.into());
}
