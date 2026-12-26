use twa::ir::read;
use twa::program::Program;
use twa::temporal::go::program_of;

const HEADER: &str = r#"{"ir":1,"language":"go"}"#;

pub fn program(records: &[&str]) -> Program {
    let text = [&[HEADER], records].concat().join("\n");
    program_of(&read(text.as_bytes()).expect("the records"))
}
