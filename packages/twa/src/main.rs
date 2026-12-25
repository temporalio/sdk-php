use std::env;
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;
use twa::run::run;

const GENERATE_BASELINE: &str = "--generate-baseline";

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let (options, arguments): (Vec<_>, Vec<_>) = env::args()
        .skip(1)
        .partition(|argument| argument == GENERATE_BASELINE);
    let [folder, names @ ..] = arguments.as_slice() else {
        return Err(format!(
            "usage: twa <project folder> <infected function>... [{GENERATE_BASELINE}]"
        )
        .into());
    };
    let answer = run(Path::new(folder), names, !options.is_empty())?;
    print!("{}", answer.text);
    Ok(if answer.is_success {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
