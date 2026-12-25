use super::attributes::{STUBS, has};
use super::durations::DURATIONS_WITHOUT_THE_CLOCK;
use super::handlers::handlers;
use super::infected::clean_with;
use crate::php::Borders;

const SDK: &str = "vendor/temporal/sdk/";
const SIDE_EFFECT: &[u8] = b"sideEffect";

pub const BORDERS: Borders = Borders {
    is_closed: |file| file.starts_with(SDK),
    keeps_the_result: |function| function.original_name.as_bytes() == SIDE_EFFECT,
    runs_elsewhere: |class| has(&class.attributes, STUBS),
    clean_functions: DURATIONS_WITHOUT_THE_CLOCK,
    clean_with,
    methods_of_start: handlers,
};
