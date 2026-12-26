use crate::folder::{Folder, failure};
use crate::real_sdk::{all_are, class_of, real_sdk};
use twa::graph::Colour::{Green, NotKnown};
use twa::temporal::infected::clean_with;

const PARAMETERS: &str = "Workflow\\WorkflowContextInterface $context, \
     Temporal\\Worker\\Environment\\EnvironmentInterface $environment";

#[test]
fn a_question_about_the_replay_is_not_known() {
    all_are(
        NotKnown,
        PARAMETERS,
        &[
            "return Workflow::isReplaying()",
            "return Workflow::getCurrentContext()->isReplaying()",
            "return $context->isReplaying()",
            "return $environment->isReplaying()",
            "return Workflow::await(fn() => Workflow::isReplaying())",
        ],
    );
}

#[test]
fn an_answer_that_a_replay_repeats_is_clean() {
    all_are(
        Green,
        PARAMETERS,
        &[
            "return Workflow::getInfo()->historyLength",
            "return Workflow::getInfo()->attempt",
            "return $context->now()",
            "return Workflow::getLogger()->info('x')",
        ],
    );
}

#[test]
fn each_function_of_the_sdk_that_tells_the_replay_is_in_the_table() {
    let files = real_sdk();
    let files = files
        .iter()
        .filter(|(_, text)| text.contains("function isReplaying(): bool\n"));
    let functions = files.map(|(name, _)| format!("{}::isReplaying", class_of(name)));
    let mut functions: Vec<_> = functions.collect();
    functions.sort_unstable();
    let expected = [
        "Temporal\\Internal\\Workflow\\WorkflowContext::isReplaying",
        "Temporal\\Worker\\Environment\\Environment::isReplaying",
        "Temporal\\Workflow::isReplaying",
    ];
    assert_eq!(functions, expected);
    let absent = functions
        .iter()
        .filter(|function| clean_with(function).is_none());
    assert_eq!(absent.collect::<Vec<_>>(), [""; 0]);
}

#[test]
fn the_report_tells_why_the_line_is_undecided() {
    let app = "<?php
use Temporal\\Workflow;
#[Workflow\\WorkflowInterface]
class Order {
    #[Workflow\\WorkflowMethod]
    public function run() {
        if (!Workflow::isReplaying()) {
            return 5;
        }
    }
}
";
    let expected = "Order::run is undecided
    app.php:7 if (!Workflow::isReplaying()) {
        calls Temporal\\Workflow::isReplaying
            the answer is different in a replay: only a log can depend on it

Workflows: 1. Root functions: 0 red, 1 undecided, 0 green. Undecided lines: 1 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(Folder::with(&[("app.php", app)]).check(), failure(expected));
}
