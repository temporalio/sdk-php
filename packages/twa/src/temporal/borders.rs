use super::attributes::{STUBS, has};
use super::closed::is_closed;
use super::handlers::handlers;
use super::infected::clean_with;
use crate::php::Borders;

const SIDE_EFFECT: &[u8] = b"sideEffect";
const LOGGER: &str = "Temporal\\Workflow::getLogger";

pub const BORDERS: Borders = Borders {
    is_closed,
    keeps_the_result: |function| function.original_name.as_bytes() == SIDE_EFFECT,
    gives_a_clean_object: |function| function == LOGGER,
    runs_elsewhere: |class| has(&class.attributes, STUBS),
    clean_with,
    methods_of_start: handlers,
};
