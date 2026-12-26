use crate::real_sdk::real_sdk;
use twa::temporal::steps::{NO_STEP, meaning};

#[test]
fn each_public_function_of_the_workflow_has_an_answer() {
    let files = real_sdk();
    let mut files = files.iter();
    let file = files.find(|(name, _)| name.ends_with("/src/Workflow.php"));
    let (_, text) = file.expect("the file of the workflow");
    let public = text.lines().filter_map(|line| {
        let function = line.strip_prefix("    public static function ")?;
        let (name, _) = function.split_once('(')?;
        Some(format!("Temporal\\Workflow::{name}"))
    });
    let mut no_step: Vec<_> = public
        .filter(|function| meaning(function).is_none())
        .collect();
    no_step.sort_unstable();
    let expected = NO_STEP.split_whitespace();
    let expected = expected.map(|function| format!("Temporal\\Workflow::{function}"));
    let mut expected: Vec<_> = expected.collect();
    expected.sort_unstable();
    assert_eq!(no_step, expected);
}
