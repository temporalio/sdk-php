use super::attributes::{STUBS, has};
use super::handlers::handlers;
use super::infected::{CARBON, clean_with};
use crate::php::Borders;

const SDK: &str = "vendor/temporal/sdk/";
const SIDE_EFFECT: &[u8] = b"sideEffect";

pub const BORDERS: Borders = Borders {
    is_closed: |file| file.starts_with(SDK) || file.starts_with(CARBON),
    keeps_the_result: |function| function.original_name.as_bytes() == SIDE_EFFECT,
    runs_elsewhere: |class| has(&class.attributes, STUBS),
    clean_with,
    methods_of_start: handlers,
};
