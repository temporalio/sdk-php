use crate::kit::{Answer, PHP, twa};
use std::io::Read;
use std::process::{Command, Stdio};

const USAGE: &str = "Usage: twa lint [--json] <project> [<workflow class>]\n";

fn stopped(errors: &str) -> Answer {
    Answer { code: Some(2), output: String::new(), errors: errors.into() }
}

#[test]
fn no_argument_gives_the_usage() {
    assert_eq!(twa(&[]), stopped(USAGE));
}

#[test]
fn an_absent_project_argument_gives_the_usage() {
    assert_eq!(twa(&["lint"]), stopped(USAGE));
}

#[test]
fn two_classes_give_the_usage() {
    assert_eq!(twa(&["lint", PHP, "App\\Lint\\CleanWorkflow", "App\\Lint\\DeepCallWorkflow"]), stopped(USAGE));
}

#[test]
fn a_different_command_gives_the_usage() {
    assert_eq!(twa(&["check", PHP]), stopped(USAGE));
}

#[test]
fn an_unknown_option_is_named() {
    assert_eq!(twa(&["lint", "--text", PHP]), stopped("The command lint has no option --text. Remove --text.\n"));
}

#[test]
fn an_absent_class_is_named() {
    let errors = "The class App\\Lint\\MissingWorkflow does not exist. Give the name of a workflow class.\n";

    assert_eq!(twa(&["lint", PHP, "App\\Lint\\MissingWorkflow"]), stopped(errors));
}

#[test]
fn an_absent_project_is_named() {
    assert_eq!(twa(&["lint", "tests/absent"]), stopped("tests/absent/composer.json: No such file or directory (os error 2)\n"));
}

#[test]
fn a_closed_output_ends_the_command_quietly() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_twa"));
    let command = command.current_dir(env!("CARGO_MANIFEST_DIR")).args(["lint", PHP, "App\\Lint\\CleanWorkflow"]);
    let mut child = command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    drop(child.stdout.take());
    let mut errors = String::new();
    child.stderr.take().unwrap().read_to_string(&mut errors).unwrap();

    assert_eq!(child.wait().unwrap().code(), Some(141));
    assert_eq!(errors, "");
}
