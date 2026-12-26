use std::env;
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;
use twa::run::{Answer, run};

const GENERATE_BASELINE: &str = "--generate-baseline";

fn main() -> ExitCode {
    match answer() {
        Ok(answer) => {
            print!("{}", answer.text);
            if answer.is_success {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn answer() -> Result<Answer, Box<dyn Error>> {
    let (options, arguments): (Vec<_>, Vec<_>) = env::args()
        .skip(1)
        .partition(|argument| argument == GENERATE_BASELINE);
    let [folder] = arguments.as_slice() else {
        return Err(format!("usage: twa <project folder> [{GENERATE_BASELINE}]").into());
    };
    run(Path::new(folder), !options.is_empty())
}
