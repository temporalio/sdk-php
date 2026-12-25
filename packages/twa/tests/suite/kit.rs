use std::process::{Command, Output};

pub const PHP: &str = "tests/php";
pub const PROJECT_LINT: &str = "tests/php/project-lint";

#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub code: Option<i32>,
    pub output: String,
    pub errors: String,
}

impl From<Output> for Answer {
    fn from(Output { status, stdout, stderr }: Output) -> Self {
        Self { code: status.code(), output: String::from_utf8(stdout).unwrap(), errors: String::from_utf8(stderr).unwrap() }
    }
}

pub fn twa(arguments: &[&str]) -> Answer {
    Command::new(env!("CARGO_BIN_EXE_twa")).current_dir(env!("CARGO_MANIFEST_DIR")).args(arguments).output().unwrap().into()
}
