use super::super::class::{ENVIRONMENT, INPUT, OUTPUT, PURE, RANDOM, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["crypto"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (RANDOM, &["crypto\\rand::generate"]),
            (INPUT, &["crypto\\rand::loadfile"]),
            (OUTPUT, &["crypto\\rand::writefile"]),
            (ENVIRONMENT, &["crypto\\cipher::getalgorithms", "crypto\\cipher::hasalgorithm", "crypto\\hash::getalgorithms", "crypto\\hash::hasalgorithm"]),
            (SHARED_STATE, &["crypto\\rand::cleanup", "crypto\\rand::seed"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
