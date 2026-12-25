use crate::real_sdk::all_are;
use twa::graph::Colour::{Green, PossiblyRed, Red};

const PARAMETERS: &str = "Psr\\Log\\LoggerInterface $logger";

#[test]
fn the_logger_of_the_workflow_is_clean() {
    all_are(
        Green,
        PARAMETERS,
        &[
            "Workflow::getLogger()->info('x')",
            "(Workflow::getLogger())->info('x', ['y' => 1])",
            "Workflow::getLogger()?->info('x')",
        ],
    );
}

#[test]
fn a_different_logger_can_write_a_file() {
    all_are(
        PossiblyRed,
        PARAMETERS,
        &[
            "$logger->info('x')",
            "$copy = Workflow::getLogger(); $copy->info('x')",
        ],
    );
}

#[test]
fn an_argument_of_the_logger_runs() {
    all_are(
        Red,
        PARAMETERS,
        &["Workflow::getLogger()->info(\\uniqid())"],
    );
}
