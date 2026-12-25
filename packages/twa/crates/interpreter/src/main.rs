use std::io::Write;
use std::process::ExitCode;
use twa_php::source::{self, Problem};

const STACK_SIZE: usize = 256 * 1024 * 1024;
const UNKNOWN: u8 = 3;
const WRONG_USE: u8 = 2;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [command, path] = &arguments[..] else {
        eprintln!("front run|graph <file.php>");

        return ExitCode::from(WRONG_USE);
    };
    let source = match std::fs::read(path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("{path}: {error}");

            return ExitCode::from(WRONG_USE);
        }
    };
    let (command, path) = (command.clone(), path.clone());
    let work = move || if command == "graph" { graph(&source, &path) } else { run(&source, &path) };
    let result = std::thread::Builder::new().stack_size(STACK_SIZE).spawn(work).map(std::thread::JoinHandle::join);

    result.ok().and_then(Result::ok).unwrap_or(ExitCode::FAILURE)
}

fn run(source: &[u8], path: &str) -> ExitCode {
    let report = interpreter::run(source, path, &interpreter::host::NoLibrary);
    let _ = std::io::stdout().write_all(&report.printed);
    match report.unknown {
        None => ExitCode::SUCCESS,
        Some(unknown) => {
            eprintln!("{}: {}: {}", unknown.line, unknown.kind, unknown.reason);

            ExitCode::from(UNKNOWN)
        }
    }
}

fn graph(source: &[u8], path: &str) -> ExitCode {
    match source::compile(source, &path.into(), 0) {
        Ok(compiled) => {
            for (id, function) in compiled.functions.iter().enumerate() {
                println!("{}: {}", id, function.routine);
            }

            ExitCode::SUCCESS
        }
        Err(Problem::Unknown(line, reason) | Problem::Fatal(line, reason) | Problem::Parse(line, reason)) => {
            eprintln!("{line}: {reason}");

            ExitCode::from(UNKNOWN)
        }
    }
}
