use std::env;
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;
use twa::model::{CHECK_ONE_MODEL, check_one_model};
use twa::run::{Answer, run, run_model};

const GENERATE_BASELINE: &str = "--generate-baseline";
const MODEL: &str = "model";

fn main() -> ExitCode {
    if let [_, option, folder] = env::args().collect::<Vec<_>>().as_slice()
        && option == CHECK_ONE_MODEL
    {
        let Err(error) = check_one_model(folder);
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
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
    if let [_, command, folder] = env::args().collect::<Vec<_>>().as_slice()
        && command == MODEL
    {
        let answer = run_model(Path::new(folder), &env::current_exe()?);
        return answer.map_err(|error| -> Box<dyn Error> { error });
    }
    let (options, arguments): (Vec<_>, Vec<_>) = env::args()
        .skip(1)
        .partition(|argument| argument == GENERATE_BASELINE);
    let [folder] = arguments.as_slice() else {
        let usage = format!(
            "usage: twa <project folder> [{GENERATE_BASELINE}]\n       twa {MODEL} <project folder>"
        );
        return Err(usage.into());
    };
    run(Path::new(folder), !options.is_empty())
}
