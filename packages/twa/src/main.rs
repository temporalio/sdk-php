use std::env;
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;
use twa::run::run;

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [folder, names @ ..] = arguments.as_slice() else {
        return Err("usage: twa <project folder> <infected function>...".into());
    };
    let answer = run(Path::new(folder), names)?;
    print!("{}", answer.text);
    Ok(if answer.is_success {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
