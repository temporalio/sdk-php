use std::env;
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;
use twa::model::{CHECK_ONE_MODEL, check_one_model};
use twa::run::{Answer, run};

const GENERATE_BASELINE: &str = "--generate-baseline";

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
    let (options, arguments): (Vec<_>, Vec<_>) = env::args()
        .skip(1)
        .partition(|argument| argument == GENERATE_BASELINE);
    let [folder] = arguments.as_slice() else {
        return Err(format!("usage: twa <project folder> [{GENERATE_BASELINE}]").into());
    };
    run(Path::new(folder), !options.is_empty())
}
